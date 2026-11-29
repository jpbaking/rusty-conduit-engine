//! Reverse proxy: a local HTTP/HTTPS + SOCKS4/4a/5 server published on the SSH target with
//! a remote forward (for example `ssh -R`), so clients there egress through this machine.
//!
//! It is a second engine [`Server`] whose [`RoutingState`] egresses through the built-in
//! `direct` profile only. The forward path's tunnel profile must never be used here because
//! that would send traffic straight back to the SSH target. MITM therefore gets its own state
//! and certificate cache.
//!
//! The reverse allow/block filter is handed to the direct dialer only (through
//! [`DialerOptions`], not [`RoutingInput::filter`]): the dialer checks the requested name and
//! every locally resolved IP, so an IP/CIDR-only allowlist still admits a hostname that
//! resolves into it, and DNS-to-blocked-IP bypasses are refused.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::filter::HostFilter;
use crate::logging::Logger;
use crate::mitm::MitmState;
use crate::net::KeepaliveSettings;
use crate::routing::{
    RoutingInput, RoutingSetupError, RoutingState, SharedRouting, DEFAULT_CONNECT_TIMEOUT,
};
use crate::server::{
    ListenPlan, ListenerRole, ProtocolHandlers, Server, ShutdownReport, DEFAULT_MAX_CONNECTIONS,
};
use crate::upstream::DialerOptions;

/// One reverse listener: `remote` on the remote end forwards to `local` on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReverseForward {
    pub remote: SocketAddr,
    pub local: SocketAddr,
}

impl ReverseForward {
    /// The forward spec, `remote_ip:remote_port:local_ip:local_port` (IPv6 bracketed).
    pub fn spec(&self) -> String {
        format!("{}:{}", self.remote, self.local)
    }
}

/// Options for a [`ReverseProxy`]: which remote ports to publish, where to bind locally, and how
/// the direct dialer should filter and keep alive.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ReverseProxyOptions {
    /// Bind address for the remote forwards (where the remote end exposes them).
    pub remote_bind: IpAddr,
    /// Remote HTTP/HTTPS port; `0` disables it.
    pub http_port: u16,
    /// Remote SOCKS port; `0` disables it.
    pub socks_port: u16,
    /// Maximum concurrent client connections on the bound server.
    pub max_connections: usize,
    /// Reverse allow/block filter, enforced by the direct dialer (`None` = unfiltered).
    pub filter: Option<HostFilter>,
    /// Whether HTTPS MITM inspection is enabled for the reverse routing.
    pub mitm_enabled: bool,
    /// TCP keepalive for upstream sockets (`None` = disabled).
    pub keepalive: Option<KeepaliveSettings>,
}

impl Default for ReverseProxyOptions {
    fn default() -> Self {
        Self {
            remote_bind: IpAddr::V4(Ipv4Addr::LOCALHOST),
            http_port: 0,
            socks_port: 0,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            filter: None,
            mitm_enabled: false,
            keepalive: Some(KeepaliveSettings::DEFAULT),
        }
    }
}

impl ReverseProxyOptions {
    /// Whether any remote port is published (HTTP or SOCKS).
    pub fn enabled(&self) -> bool {
        self.http_port != 0 || self.socks_port != 0
    }

    /// Whether the same non-zero port is published for both HTTP and SOCKS (single-port
    /// multiplexing).
    pub fn is_multiplexed(&self) -> bool {
        self.http_port > 0 && self.http_port == self.socks_port
    }

    /// Plan for the reverse proxy: ephemeral loopback ports, never reachable directly from the
    /// network. They are bound once, so the remote forwards stay stable across reconnects.
    pub fn listen_plan(&self) -> ListenPlan {
        let ephemeral = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
        if self.is_multiplexed() {
            return ListenPlan::Multiplexed(ephemeral);
        }
        ListenPlan::Separate {
            http: (self.http_port > 0).then_some(ephemeral),
            socks: (self.socks_port > 0).then_some(ephemeral),
        }
    }

    /// Reverse routing: every request egresses through `direct` (local DNS), with the reverse
    /// allow/block filter enforced by the direct dialer, the configured keepalive, and the
    /// default connect timeout.
    pub fn routing(&self) -> Result<RoutingState, RoutingSetupError> {
        let input = RoutingInput {
            filter: None,
            mitm_enabled: self.mitm_enabled,
            keepalive: self.keepalive,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            ..RoutingInput::default()
        };
        let opts = DialerOptions {
            filter: self.filter.clone().map(Arc::new),
            ..DialerOptions::default()
        };
        RoutingState::from_input(&input, opts)
    }
}

/// A running reverse proxy server.
#[derive(Debug)]
pub struct ReverseProxy {
    forwards: Vec<ReverseForward>,
    token: CancellationToken,
    run: JoinHandle<ShutdownReport>,
    reaper: Option<JoinHandle<()>>,
}

impl ReverseProxy {
    /// Bind and start serving, or return `Ok(None)` when no reverse port is configured.
    ///
    /// `build_handlers` builds the [`ProtocolHandlers`] for the reverse routing; it receives the
    /// reverse [`SharedRouting`] and should give its access logger
    /// [`crate::logging::ProxyDirection::Reverse`].
    /// `mitm` is the MITM state (`None` when MITM is off). MITM must use its own state and
    /// certificate cache, never the forward path's tunnel profile.
    pub async fn start<F>(
        opts: &ReverseProxyOptions,
        mitm: Option<&MitmState>,
        logger: &Logger,
        build_handlers: F,
    ) -> Result<Option<Self>, String>
    where
        F: FnOnce(SharedRouting) -> Arc<dyn ProtocolHandlers>,
    {
        if !opts.enabled() {
            return Ok(None);
        }

        let routing = opts
            .routing()
            .map_err(|e| format!("reverse proxy routing setup failed: {e}"))?
            .shared();
        let handlers = build_handlers(routing);
        let server = Server::bind(opts.listen_plan(), handlers, logger.clone())
            .await
            .map_err(|e| format!("reverse proxy: {e}"))?
            .with_max_connections(opts.max_connections)
            .with_tcp_keepalive(opts.keepalive);

        let mut forwards = Vec::new();
        for (role, local) in server.listeners() {
            let port = match role {
                ListenerRole::Http | ListenerRole::Multiplexed => opts.http_port,
                ListenerRole::Socks => opts.socks_port,
            };
            let remote = SocketAddr::new(opts.remote_bind, port);
            let forward = ReverseForward { remote, local };
            logger.info(format!(
                "reverse {role} proxy listening on {local}, exposed on SSH target at {remote} \
                 (ssh -R {})",
                forward.spec()
            ));
            forwards.push(forward);
        }

        let token = server.shutdown_token();
        let reaper = mitm.map(|m| m.cache.spawn_reaper(token.clone(), logger.clone()));
        let run = tokio::spawn(server.run());
        Ok(Some(Self {
            forwards,
            token,
            run,
            reaper,
        }))
    }

    /// The loopback addresses the reverse proxy listens on, on this machine.
    pub fn local_listeners(&self) -> Vec<SocketAddr> {
        self.forwards.iter().map(|forward| forward.local).collect()
    }

    /// The remote forwards for the bound listeners.
    pub fn forwards(&self) -> &[ReverseForward] {
        &self.forwards
    }

    /// Stops accepting, drains in-flight connections, and joins the certificate reaper.
    pub async fn shutdown(self) -> ShutdownReport {
        self.token.cancel();
        let report = self.run.await.unwrap_or(ShutdownReport { drained: false });
        if let Some(reaper) = self.reaper {
            let _ = reaper.await;
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::{access_denied_error, is_access_denied};
    use crate::logging::{AccessLogConfig, AccessLogger, LogFormat, LogLevel};
    use crate::router::RouteRequest;
    use crate::routing::{Inbound, RouteResolver};
    use crate::server::EngineHandlers;

    fn loopback(port: u16) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
    }

    #[test]
    fn spec_brackets_ipv6() {
        let forward = ReverseForward {
            remote: "127.0.0.1:8080".parse().unwrap(),
            local: "127.0.0.1:50000".parse().unwrap(),
        };
        assert_eq!(forward.spec(), "127.0.0.1:8080:127.0.0.1:50000");
        let v6 = ReverseForward {
            remote: "[::1]:8080".parse().unwrap(),
            ..forward
        };
        assert_eq!(v6.spec(), "[::1]:8080:127.0.0.1:50000");
    }

    #[test]
    fn reverse_plan_uses_ephemeral_loopback() {
        let ephemeral = loopback(0);
        let plan = |http_port, socks_port| {
            ReverseProxyOptions {
                // The remote bind must never leak into the local listener address.
                remote_bind: "0.0.0.0".parse().unwrap(),
                http_port,
                socks_port,
                ..Default::default()
            }
            .listen_plan()
        };
        assert_eq!(plan(8888, 8888), ListenPlan::Multiplexed(ephemeral));
        assert_eq!(
            plan(8888, 1081),
            ListenPlan::Separate {
                http: Some(ephemeral),
                socks: Some(ephemeral),
            }
        );
        assert_eq!(
            plan(8888, 0),
            ListenPlan::Separate {
                http: Some(ephemeral),
                socks: None,
            }
        );
        assert_eq!(
            plan(0, 1081),
            ListenPlan::Separate {
                http: None,
                socks: Some(ephemeral),
            }
        );
    }

    /// Routes and dials `host:port` through `state` the way the engines do.
    async fn dial(state: &RoutingState, host: &str, port: u16) -> std::io::Result<()> {
        let decision = state
            .resolve(&RouteRequest {
                inbound: Inbound::Http,
                host,
                port,
                scheme: None,
                url: None,
            })
            .map_err(access_denied_error)?;
        let chain = state.registry.chain_for(&decision.targets).unwrap();
        chain
            .dial(host, port, std::time::Duration::from_secs(5))
            .await
            .map(drop)
    }

    #[tokio::test]
    async fn reverse_filter_checks_resolved_ips_for_hostnames() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { while listener.accept().await.is_ok() {} });

        let rules = |r: &[&str]| r.iter().map(|r| r.parse().unwrap()).collect::<Vec<_>>();

        // An IP/CIDR-only allowlist admits a hostname that resolves into it.
        let allow = ReverseProxyOptions {
            filter: Some(HostFilter::Allow(rules(&["127.0.0.0/8"]))),
            ..Default::default()
        }
        .routing()
        .unwrap();
        dial(&allow, "localhost", port).await.unwrap();
        dial(&allow, "127.0.0.1", port).await.unwrap();

        // A blocklist refuses a hostname that resolves to a blocked IP (DNS-to-loopback).
        let block = ReverseProxyOptions {
            filter: Some(HostFilter::Block(rules(&["127.0.0.0/8", "::1"]))),
            ..Default::default()
        }
        .routing()
        .unwrap();
        let err = dial(&block, "localhost", port).await.unwrap_err();
        assert!(is_access_denied(&err), "{err}");
    }

    #[tokio::test]
    async fn start_binds_loopback_listeners_and_reports_forwards() {
        let logger = Logger::with_writer(LogLevel::Quiet, Box::new(std::io::sink()));
        let access = AccessLogger::start(
            AccessLogConfig::new(LogLevel::Quiet, LogFormat::Text, None, None),
            logger.clone(),
        )
        .await
        .unwrap();
        let disabled = ReverseProxyOptions {
            http_port: 0,
            socks_port: 0,
            ..Default::default()
        };
        assert!(ReverseProxy::start(&disabled, None, &logger, |_| panic!(
            "handlers must not be built when no reverse port is enabled"
        ),)
        .await
        .unwrap()
        .is_none());

        let opts = ReverseProxyOptions {
            http_port: 8888,
            socks_port: 1081,
            ..Default::default()
        };
        let proxy = ReverseProxy::start(&opts, None, &logger, |routing| {
            Arc::new(EngineHandlers::from_routing(
                routing,
                access.clone(),
                logger.clone(),
            )) as Arc<dyn ProtocolHandlers>
        })
        .await
        .unwrap()
        .unwrap();
        let mut remotes: Vec<u16> = proxy.forwards().iter().map(|f| f.remote.port()).collect();
        remotes.sort_unstable();
        assert_eq!(remotes, [1081, 8888]);
        for forward in proxy.forwards() {
            assert!(forward.local.ip().is_loopback());
            assert_ne!(forward.local.port(), 0);
            tokio::net::TcpStream::connect(forward.local).await.unwrap();
        }
        proxy.shutdown().await;
        access.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn start_without_ports_does_not_call_the_closure() {
        let logger = Logger::with_writer(LogLevel::Quiet, Box::new(std::io::sink()));
        let access = AccessLogger::start(
            AccessLogConfig::new(LogLevel::Quiet, LogFormat::Text, None, None),
            logger.clone(),
        )
        .await
        .unwrap();
        let closure = |_routing: SharedRouting| -> Arc<dyn ProtocolHandlers> {
            panic!("the closure must not be called when no reverse port is enabled");
        };
        let result = ReverseProxy::start(&ReverseProxyOptions::default(), None, &logger, closure)
            .await
            .unwrap();
        assert!(result.is_none());
        access.shutdown().await.unwrap();
    }
}
