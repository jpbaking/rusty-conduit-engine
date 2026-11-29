//! Routing and upstream-profile model shared by every rusty-conduit CLI.
//!
//! The serde types here ([`RoutingConfig`], [`RuleConfig`], [`ProfileConfig`], ...) describe
//! the Auto Switch model: named upstream profiles and the routing table (with optional
//! per-inbound split overrides). They are deserialized by the CLIs from their own file
//! formats; this crate never reads configuration files itself.
//!
//! [`RoutingInput`] gathers everything needed to validate and compile that model (profiles,
//! routing table, global destination filter, MITM flag, active listeners, keepalive and
//! connect timeout) without depending on any CLI configuration type. [`RoutingState`] is
//! one compiled, immutable snapshot (router + upstream dialers) and [`SharedRouting`] the
//! lock-free hot-swappable handle the protocol engines read from.
//!
//! [`RoutingCounters`] (reachable as [`RoutingState::counters`]) holds live per-profile and
//! per-rule traffic counters (`active`, `bytes_in`, `bytes_out`, `hits`) updated by the HTTP,
//! MITM, and SOCKS engines.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};

use crate::filter::AccessDenied;
use crate::filter::HostFilter;
use crate::net::KeepaliveSettings;
use crate::router::{RouteDecision, RouteRequest, Router, RouterError};
use crate::upstream::{
    DialerOptions, HttpConnectDialer, ProfileRegistry, TlsOptions, UpstreamError,
};

/// Default per-attempt upstream connect timeout.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Name of the built-in direct-connection profile.
pub const PROFILE_DIRECT: &str = "direct";
/// Name of the built-in reject-everything profile.
pub const PROFILE_BLOCK: &str = "block";

/// Errors raised while validating the routing / profile model. Every variant is `FATAL` at
/// startup (and rejects the candidate configuration on hot-reload).
#[derive(Debug, thiserror::Error)]
pub enum RoutingError {
    #[error("invalid profile `{profile}`: {message}")]
    InvalidProfile { profile: String, message: String },
    #[error(
        "ambiguous password source for profile `{profile}`: use only one of password, password_env, password_file"
    )]
    AmbiguousPassword { profile: String },
    #[error("profile `{profile}`: failed to resolve password: {message}")]
    ResolvePassword { profile: String, message: String },
    #[error("{location} references unknown profile `{target}`")]
    UnknownProfile { location: String, target: String },
    #[error("{location} has an empty failover chain")]
    EmptyTarget { location: String },
    #[error(
        "profile `{profile}` points to this server's own listener {listener} (self-loop); \
         refusing to start"
    )]
    SelfLoop { profile: String, listener: String },
    #[error("invalid routing configuration: {0}")]
    Routing(#[from] RouterError),
}

/// Inbound protocol family (`inbound = "http" | "socks"` rule matcher).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Inbound {
    Http,
    Socks,
}

impl Inbound {
    /// Every inbound family, in display order.
    pub const ALL: [Inbound; 2] = [Inbound::Http, Inbound::Socks];
}

impl fmt::Display for Inbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Http => "http",
            Self::Socks => "socks",
        })
    }
}

/// Error parsing an [`Inbound`] name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid inbound `{0}` (expected `http` or `socks`)")]
pub struct ParseInboundError(pub String);

impl FromStr for Inbound {
    type Err = ParseInboundError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "http" => Ok(Self::Http),
            "socks" => Ok(Self::Socks),
            other => Err(ParseInboundError(other.to_string())),
        }
    }
}

/// A TOML value that may be written as a single item or as a list (`"a"` or `["a", "b"]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T> OneOrMany<T> {
    /// All values as a slice (one element for the single form).
    pub fn as_slice(&self) -> &[T] {
        match self {
            Self::One(v) => std::slice::from_ref(v),
            Self::Many(v) => v,
        }
    }
}

/// A routing target: one profile name (`"corp"`) or an ordered failover chain
/// (`["corp", "backup", "direct"]`).
pub type Target = OneOrMany<String>;

/// One `port` matcher entry: a number (`443`) or an inclusive range string (`"8000-8080"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PortSpec {
    Port(u16),
    Range(String),
}

/// `host_levels = { min = M, max = N }` matcher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostLevels {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
}

/// One `[[routing.rules]]` entry, as written in the file. Matching semantics live in the
/// router; here every field is only parsed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inbound: Option<Inbound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_wildcard: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_regex: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cidr: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<OneOrMany<PortSpec>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_levels: Option<HostLevels>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bypass: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekday: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url_wildcard: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url_regex: Option<OneOrMany<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keyword: Option<OneOrMany<String>>,
    /// Matches unconditionally (AirSwitch `TrueCondition`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub match_all: bool,
    /// Skips the rule (AirSwitch `FalseCondition`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// Per-rule override of `[routing].resolve_dns`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolve_dns: Option<bool>,
    /// Skip HTTPS MITM interception when this rule matches a `CONNECT` request (opaque tunnel
    /// instead). Off by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bypass_mitm: bool,
    pub target: Target,
}

/// `[routing.http]` / `[routing.socks]` split override table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutingTableConfig {
    /// Fallback when no rule matches (if absent: `[routing].default` when `inherit`, else `direct`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Target>,
    /// Fall back to the unified `[routing]` table when no override rule matches.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inherit: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleConfig>,
}

/// Unified `[routing]` table plus optional split overrides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutingConfig {
    #[serde(default = "default_target")]
    pub default: Target,
    /// Match hostnames against IP/CIDR rules via local DNS (off by default: no DNS leaks).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resolve_dns: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http: Option<RoutingTableConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub socks: Option<RoutingTableConfig>,
}

fn default_target() -> Target {
    OneOrMany::One(PROFILE_DIRECT.to_string())
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self {
            default: default_target(),
            resolve_dns: false,
            rules: Vec::new(),
            http: None,
            socks: None,
        }
    }
}

impl RoutingConfig {
    /// Total number of rules across the unified and split tables.
    pub fn rule_count(&self) -> usize {
        self.rules.len()
            + self.http.as_ref().map_or(0, |t| t.rules.len())
            + self.socks.as_ref().map_or(0, |t| t.rules.len())
    }

    /// The default target of the table used for `inbound` traffic (no rule evaluation).
    pub fn default_for(&self, inbound: Inbound) -> &Target {
        let split = match inbound {
            Inbound::Http => self.http.as_ref(),
            Inbound::Socks => self.socks.as_ref(),
        };
        match split {
            Some(t) => match (&t.default, t.inherit) {
                (Some(d), _) => d,
                (None, true) => &self.default,
                (None, false) => {
                    static DIRECT: std::sync::OnceLock<Target> = std::sync::OnceLock::new();
                    DIRECT.get_or_init(default_target)
                }
            },
            None => &self.default,
        }
    }
}

/// Upstream profile type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileType {
    Direct,
    Block,
    Http,
    Https,
    Socks4a,
    Socks5,
    /// Per-scheme proxy selection (AirSwitch `FixedProfile`); `fixed` is accepted as an alias.
    #[serde(alias = "fixed")]
    Composite,
    /// Caller-supplied dialer (SSH channel, tunnel, ...), registered through
    /// [`DialerOptions::with_external`] / [`RoutingState::with_external`]. API-only: never
    /// accepted from configuration files.
    #[serde(skip)]
    External,
}

impl ProfileType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Block => "block",
            Self::Http => "http",
            Self::Https => "https",
            Self::Socks4a => "socks4a",
            Self::Socks5 => "socks5",
            Self::Composite => "composite",
            Self::External => "external",
        }
    }

    /// Whether this type dials a remote proxy at `host:port`.
    pub fn is_proxy(self) -> bool {
        matches!(
            self,
            Self::Http | Self::Https | Self::Socks4a | Self::Socks5
        )
    }
}

impl fmt::Display for ProfileType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One `[profiles.<name>]` table.
///
/// Serializing writes `password` as stored; callers that persist a config
/// must not keep secrets inline.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileConfig {
    #[serde(rename = "type")]
    pub kind: ProfileType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_file: Option<PathBuf>,
    /// Targets matching this list go `direct` instead (AirSwitch `bypassList`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bypass: Vec<String>,
    /// `https` only: skip upstream proxy certificate verification (default false).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tls_insecure_skip_verify: bool,
    /// `composite` only: profile used for `http://` traffic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_proxy: Option<String>,
    /// `composite` only: profile used for `https://` traffic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub https_proxy: Option<String>,
    /// `composite` only: profile used for everything else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_proxy: Option<String>,
}

impl fmt::Debug for ProfileConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfileConfig")
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("password_env", &self.password_env)
            .field("password_file", &self.password_file)
            .field("bypass", &self.bypass)
            .field("tls_insecure_skip_verify", &self.tls_insecure_skip_verify)
            .field("http_proxy", &self.http_proxy)
            .field("https_proxy", &self.https_proxy)
            .field("fallback_proxy", &self.fallback_proxy)
            .finish()
    }
}

impl ProfileConfig {
    /// A profile of `kind` with every optional field unset.
    pub fn of_kind(kind: ProfileType) -> Self {
        Self {
            kind,
            host: None,
            port: None,
            username: None,
            password: None,
            password_env: None,
            password_file: None,
            bypass: Vec::new(),
            tls_insecure_skip_verify: false,
            http_proxy: None,
            https_proxy: None,
            fallback_proxy: None,
        }
    }

    /// Redacted upstream address for logs and diagnostics (`scheme://host:port`), never
    /// carrying credentials. `direct`/`block`/`composite` render as their type name.
    pub fn redacted_upstream(&self) -> String {
        match (self.kind.is_proxy(), &self.host, self.port) {
            (true, Some(host), Some(port)) => {
                let host = if host.contains(':') && !host.starts_with('[') {
                    format!("[{host}]")
                } else {
                    host.clone()
                };
                format!("{}://{host}:{port}", self.kind)
            }
            _ => self.kind.as_str().to_string(),
        }
    }

    /// Number of configured password sources (`password`, `password_env`, `password_file`).
    pub(crate) fn password_source_count(&self) -> usize {
        [
            self.password.is_some(),
            self.password_env.is_some(),
            self.password_file.is_some(),
        ]
        .into_iter()
        .filter(|set| *set)
        .count()
    }

    /// Resolve the password from whichever single source is configured (file contents have
    /// a trailing `\n` / `\r\n` trimmed). Errors never include the secret itself.
    pub fn resolve_password(&self, name: &str) -> Result<Option<String>, RoutingError> {
        let err = |message: String| RoutingError::ResolvePassword {
            profile: name.to_string(),
            message,
        };
        if self.password_source_count() > 1 {
            return Err(RoutingError::AmbiguousPassword {
                profile: name.to_string(),
            });
        }
        if let Some(p) = &self.password {
            return Ok(Some(p.clone()));
        }
        if let Some(var) = &self.password_env {
            return std::env::var(var)
                .map(Some)
                .map_err(|e| err(format!("environment variable {var}: {e}")));
        }
        if let Some(path) = &self.password_file {
            let text = fs::read_to_string(path)
                .map_err(|e| err(format!("password file {}: {e}", path.display())))?;
            return Ok(Some(trim_newline(&text).to_string()));
        }
        Ok(None)
    }
}
// ---------------------------------------------------------------------------
// Routing input
// ---------------------------------------------------------------------------

/// Everything needed to validate and compile the routing model, independent of how a CLI
/// loads its configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RoutingInput {
    /// Declared upstream profiles (built-ins are added by [`Self::profiles_with_builtins`]).
    pub profiles: BTreeMap<String, ProfileConfig>,
    pub routing: RoutingConfig,
    /// Global destination filter (`None` = unfiltered).
    pub filter: Option<HostFilter>,
    /// Whether HTTPS MITM inspection is enabled (affects URL-rule notices only).
    pub mitm_enabled: bool,
    /// Active `(bind, port)` listener addresses, used for self-loop detection.
    pub listeners: Vec<SocketAddr>,
    /// TCP keepalive for upstream sockets (`None` = disabled).
    pub keepalive: Option<KeepaliveSettings>,
    /// Per-attempt upstream connect timeout.
    pub connect_timeout: Duration,
}

impl Default for RoutingInput {
    fn default() -> Self {
        Self {
            profiles: BTreeMap::new(),
            routing: RoutingConfig::default(),
            filter: None,
            mitm_enabled: false,
            listeners: Vec::new(),
            keepalive: Some(KeepaliveSettings::DEFAULT),
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }
}

impl RoutingInput {
    /// Whether `name` is a declared or built-in profile.
    pub fn has_profile(&self, name: &str) -> bool {
        name == PROFILE_DIRECT || name == PROFILE_BLOCK || self.profiles.contains_key(name)
    }

    /// Declared profiles plus the built-in `direct` and `block` profiles (unless redeclared).
    pub fn profiles_with_builtins(&self) -> BTreeMap<String, ProfileConfig> {
        let mut all = self.profiles.clone();
        for (name, kind) in [
            (PROFILE_DIRECT, ProfileType::Direct),
            (PROFILE_BLOCK, ProfileType::Block),
        ] {
            all.entry(name.to_string())
                .or_insert_with(|| ProfileConfig::of_kind(kind));
        }
        all
    }

    /// Validate exactly like [`Self::validate`] and return the compiled [`Router`], so a caller
    /// that validates and then routes compiles the rules once instead of twice.
    pub fn compile(&self) -> Result<Router, RoutingError> {
        self.validate_profiles()?;
        self.validate_targets()?;
        self.validate_no_self_loop()?;
        Ok(Router::from_input(self)?)
    }

    /// Fully validate the routing model: profile shapes, password sources, profile
    /// references, self-loops against [`Self::listeners`], and every rule, bypass list, and
    /// composite profile exactly as the router will compile them.
    pub fn validate(&self) -> Result<(), RoutingError> {
        self.compile().map(|_| ())
    }

    /// Per-profile checks (names, built-in types, password sources, required fields).
    pub fn validate_profiles(&self) -> Result<(), RoutingError> {
        for (name, p) in &self.profiles {
            let invalid = |message: String| RoutingError::InvalidProfile {
                profile: name.clone(),
                message,
            };
            if name.is_empty() {
                return Err(invalid("profile name must not be empty".into()));
            }
            let builtin = match name.as_str() {
                PROFILE_DIRECT => Some(ProfileType::Direct),
                PROFILE_BLOCK => Some(ProfileType::Block),
                _ => None,
            };
            if let Some(kind) = builtin {
                if p.kind != kind {
                    return Err(invalid(format!(
                        "built-in profile `{name}` cannot be redefined as type `{}`",
                        p.kind
                    )));
                }
            }
            if p.password_source_count() > 1 {
                return Err(RoutingError::AmbiguousPassword {
                    profile: name.clone(),
                });
            }
            if p.kind.is_proxy() {
                match p.host.as_deref().map(str::trim) {
                    None | Some("") => {
                        return Err(invalid(format!("type `{}` requires `host`", p.kind)))
                    }
                    Some(_) => {}
                }
                match p.port {
                    None | Some(0) => {
                        return Err(invalid(format!(
                            "type `{}` requires a non-zero `port`",
                            p.kind
                        )))
                    }
                    Some(_) => {}
                }
            }
            if p.kind == ProfileType::Composite
                && p.http_proxy.is_none()
                && p.https_proxy.is_none()
                && p.fallback_proxy.is_none()
            {
                return Err(invalid(
                    "type `composite` requires at least one of http_proxy, https_proxy, fallback_proxy"
                        .into(),
                ));
            }
        }
        Ok(())
    }

    /// Every routing target and composite sub-profile must name an existing profile.
    pub fn validate_targets(&self) -> Result<(), RoutingError> {
        let check = |location: String, target: &Target| -> Result<(), RoutingError> {
            let names = target.as_slice();
            if names.is_empty() {
                return Err(RoutingError::EmptyTarget { location });
            }
            match names.iter().find(|n| !self.has_profile(n)) {
                Some(missing) => Err(RoutingError::UnknownProfile {
                    location,
                    target: missing.clone(),
                }),
                None => Ok(()),
            }
        };
        let check_rules = |table: &str, rules: &[RuleConfig]| -> Result<(), RoutingError> {
            for (i, rule) in rules.iter().enumerate() {
                let label = match &rule.name {
                    Some(n) => format!("{table} rule #{} ({n:?})", i + 1),
                    None => format!("{table} rule #{}", i + 1),
                };
                check(label, &rule.target)?;
            }
            Ok(())
        };

        check("[routing].default".into(), &self.routing.default)?;
        check_rules("[routing]", &self.routing.rules)?;
        for (key, table) in [("http", &self.routing.http), ("socks", &self.routing.socks)] {
            if let Some(t) = table {
                if let Some(d) = &t.default {
                    check(format!("[routing.{key}].default"), d)?;
                }
                check_rules(&format!("[routing.{key}]"), &t.rules)?;
            }
        }
        for (name, p) in &self.profiles {
            for (field, sub) in [
                ("http_proxy", &p.http_proxy),
                ("https_proxy", &p.https_proxy),
                ("fallback_proxy", &p.fallback_proxy),
            ] {
                if let Some(sub) = sub {
                    if !self.has_profile(sub) {
                        return Err(RoutingError::UnknownProfile {
                            location: format!("profile `{name}` {field}"),
                            target: sub.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// Reject any proxy profile whose `host:port` is one of [`Self::listeners`].
    ///
    /// `localhost` counts as `127.0.0.1` / `::1`. When a listener binds an unspecified
    /// address (`0.0.0.0` / `::`), loopback and unspecified upstream addresses also count.
    /// Hostnames other than `localhost` are not resolved (no DNS at validation time).
    pub fn validate_no_self_loop(&self) -> Result<(), RoutingError> {
        for (name, p) in &self.profiles {
            let (true, Some(host), Some(port)) = (p.kind.is_proxy(), &p.host, p.port) else {
                continue;
            };
            if let Some(l) = self
                .listeners
                .iter()
                .find(|l| l.port() == port && host_targets_listener(host, l.ip()))
            {
                return Err(RoutingError::SelfLoop {
                    profile: name.clone(),
                    listener: l.to_string(),
                });
            }
        }
        Ok(())
    }
}

/// Canonicalize IPv4-mapped IPv6 (`::ffff:a.b.c.d`) to IPv4.
fn canonical_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

/// Whether an upstream `host` (IP literal or `localhost`) reaches a listener bound on `bind`.
pub fn host_targets_listener(host: &str, bind: IpAddr) -> bool {
    let host = host.trim().trim_end_matches('.');
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let candidates: Vec<IpAddr> = if host.eq_ignore_ascii_case("localhost") {
        vec![
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
        ]
    } else {
        match host.parse::<IpAddr>() {
            Ok(ip) => vec![canonical_ip(ip)],
            Err(_) => return false,
        }
    };
    let bind = canonical_ip(bind);
    candidates.into_iter().any(|ip| {
        if bind.is_unspecified() {
            ip.is_loopback() || ip.is_unspecified()
        } else {
            ip == bind
        }
    })
}

/// Strip one trailing `\n` / `\r\n` (secret files).
pub(crate) fn trim_newline(text: &str) -> &str {
    text.strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text)
}

// ---------------------------------------------------------------------------
// Compiled routing state
// ---------------------------------------------------------------------------
#[derive(Debug, thiserror::Error)]
pub enum RoutingSetupError {
    #[error(transparent)]
    Router(#[from] RouterError),
    #[error(transparent)]
    Upstream(#[from] UpstreamError),
}

/// One immutable snapshot of everything needed to route and dial a request: the compiled
/// [`Router`], the [`ProfileRegistry`] of tunnel dialers, the `http` / `https` proxy
/// profiles usable for absolute-form plain HTTP forwarding, the global destination filter,
/// timeouts, keepalive, and the generation that produced it. Cheap to clone.
#[derive(Clone)]
pub struct RoutingState {
    pub router: Arc<Router>,
    pub registry: Arc<ProfileRegistry>,
    /// `http` / `https` profiles by name, for absolute-form plain HTTP forwarding.
    pub forward_proxies: Arc<BTreeMap<String, HttpConnectDialer>>,
    /// Per-attempt upstream connect timeout.
    pub connect_timeout: Duration,
    /// TCP keepalive for accepted client sockets and upstream sockets (`None` = disabled).
    pub keepalive: Option<KeepaliveSettings>,
    /// Global destination filter (also compiled into the router and `direct` dialers).
    pub filter: Option<Arc<HostFilter>>,
    /// `0` for the startup configuration, incremented by every successful reload.
    pub config_generation: u64,
    /// Live per-profile / per-rule traffic counters. A fresh state starts with empty
    /// counters; pass the previous snapshot's to [`Self::with_counters`] on reload to keep
    /// them accumulating across generations.
    pub counters: RoutingCounters,
}

impl fmt::Debug for RoutingState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoutingState")
            .field("config_generation", &self.config_generation)
            .field("registry", &self.registry)
            .field(
                "forward_proxies",
                &self.forward_proxies.keys().collect::<Vec<_>>(),
            )
            .field("connect_timeout", &self.connect_timeout)
            .field("keepalive", &self.keepalive)
            .field("filter", &self.filter)
            .field("counters", &self.counters)
            .finish_non_exhaustive()
    }
}

// ---------------------------------------------------------------------------
// Traffic counters
// ---------------------------------------------------------------------------

/// Live traffic counters of one profile or rule.
#[derive(Debug, Default)]
pub struct TrafficCounters {
    active: AtomicU64,
    bytes_in: AtomicU64,
    bytes_out: AtomicU64,
    hits: AtomicU64,
}

impl TrafficCounters {
    /// A point-in-time copy of the counters.
    pub fn snapshot(&self) -> TrafficSnapshot {
        TrafficSnapshot {
            active: self.active.load(Ordering::Relaxed),
            bytes_in: self.bytes_in.load(Ordering::Relaxed),
            bytes_out: self.bytes_out.load(Ordering::Relaxed),
            hits: self.hits.load(Ordering::Relaxed),
        }
    }
}

/// A point-in-time copy of [`TrafficCounters`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TrafficSnapshot {
    /// Requests / tunnels / SOCKS sessions currently in flight.
    pub active: u64,
    /// Bytes received from clients by finished requests / sessions.
    pub bytes_in: u64,
    /// Bytes sent to clients by finished requests / sessions.
    pub bytes_out: u64,
    /// Requests / tunnels / SOCKS sessions routed so far.
    pub hits: u64,
}

#[derive(Default)]
struct CountersInner {
    profiles: DashMap<String, Arc<TrafficCounters>>,
    rules: DashMap<String, Arc<TrafficCounters>>,
}

/// Per-profile and per-rule [`TrafficCounters`], shared by every clone (cheap to clone).
///
/// Every routed HTTP request, `CONNECT` tunnel, decrypted MITM request, and SOCKS session
/// counts one `hit` and is `active` until it finishes, when its client byte totals are
/// added. Profiles are keyed by the profile that served it (after failover and bypass; the
/// first target's profile when every attempt failed), rules by their `rule=` log label
/// ([`crate::router::DEFAULT_RULE_LABEL`] for table defaults). Requests denied by the
/// destination filter or rejected before routing are not counted.
#[derive(Clone, Default)]
pub struct RoutingCounters {
    inner: Arc<CountersInner>,
}

impl PartialEq for RoutingCounters {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for RoutingCounters {}

impl fmt::Debug for RoutingCounters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoutingCounters")
            .field("profiles", &self.inner.profiles.len())
            .field("rules", &self.inner.rules.len())
            .finish()
    }
}

fn counters_for(map: &DashMap<String, Arc<TrafficCounters>>, key: &str) -> Arc<TrafficCounters> {
    if let Some(c) = map.get(key) {
        return Arc::clone(&c);
    }
    Arc::clone(&map.entry(key.to_string()).or_default())
}

fn snapshots(map: &DashMap<String, Arc<TrafficCounters>>) -> BTreeMap<String, TrafficSnapshot> {
    map.iter()
        .map(|e| (e.key().clone(), e.value().snapshot()))
        .collect()
}

impl RoutingCounters {
    /// Empty counters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop the counters whose rule label or profile name the predicates reject.
    fn retain(&self, keep_rule: impl Fn(&str) -> bool, keep_profile: impl Fn(&str) -> bool) {
        self.inner.rules.retain(|k, _| keep_rule(k));
        self.inner.profiles.retain(|k, _| keep_profile(k));
    }

    /// Counters of profile `name`, if it has served anything yet.
    pub fn profile(&self, name: &str) -> Option<TrafficSnapshot> {
        self.inner.profiles.get(name).map(|c| c.snapshot())
    }

    /// Counters of the rule labelled `label`, if it has matched anything yet.
    pub fn rule(&self, label: &str) -> Option<TrafficSnapshot> {
        self.inner.rules.get(label).map(|c| c.snapshot())
    }

    /// Counters of every profile that has served traffic, by name.
    pub fn profiles(&self) -> BTreeMap<String, TrafficSnapshot> {
        snapshots(&self.inner.profiles)
    }

    /// Counters of every rule that has matched, by label.
    pub fn rules(&self) -> BTreeMap<String, TrafficSnapshot> {
        snapshots(&self.inner.rules)
    }

    /// Count one hit for `rule` and `profile` and mark it active until the returned tracker
    /// is dropped (add its byte totals first with [`TrafficTracker::finish`]).
    pub fn track(&self, rule: &str, profile: &str) -> TrafficTracker {
        let rule = counters_for(&self.inner.rules, rule);
        let profile = counters_for(&self.inner.profiles, profile);
        for c in [&rule, &profile] {
            c.hits.fetch_add(1, Ordering::Relaxed);
            c.active.fetch_add(1, Ordering::Relaxed);
        }
        TrafficTracker { rule, profile }
    }
}

/// One in-flight request / session counted by [`RoutingCounters::track`]; it stops being
/// `active` when dropped.
#[derive(Debug)]
pub struct TrafficTracker {
    rule: Arc<TrafficCounters>,
    profile: Arc<TrafficCounters>,
}

impl TrafficTracker {
    /// Add the request's client byte totals and stop counting it as active.
    pub fn finish(self, bytes_in: u64, bytes_out: u64) {
        for c in [&self.rule, &self.profile] {
            c.bytes_in.fetch_add(bytes_in, Ordering::Relaxed);
            c.bytes_out.fetch_add(bytes_out, Ordering::Relaxed);
        }
    }
}

impl Drop for TrafficTracker {
    fn drop(&mut self) {
        for c in [&self.rule, &self.profile] {
            c.active.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// Runtime state shared by the listeners and every protocol engine; swapped atomically on
/// reload.
pub type SharedRouting = Arc<ArcSwap<RoutingState>>;

/// Decides where a request goes; the HTTP and SOCKS engines dispatch through an
/// `Arc<dyn RouteResolver>`.
///
/// Implemented by [`RoutingState`] (one fixed snapshot), by [`ArcSwap<RoutingState>`] and
/// [`SharedRouting`] (hot-reloadable). Custom resolvers can override decisions while reusing
/// a [`RoutingState`] for dialing.
///
/// Hot reload: the engines call [`Self::pin`] once per client connection (HTTP), per
/// request (SOCKS), or per decrypted request (MITM with URL rules), then route and dial
/// through the pinned view only, so a reload never changes routing mid-connection.
pub trait RouteResolver: Send + Sync + fmt::Debug {
    /// Route one request: destination-filter check plus rule evaluation.
    fn resolve(&self, req: &RouteRequest<'_>) -> Result<RouteDecision, AccessDenied>;

    /// The snapshot that dials decisions from [`Self::resolve`]: upstream registry,
    /// absolute-form forward proxies, connect timeout, keepalive, and generation.
    fn state(&self) -> Arc<RoutingState>;

    /// A view whose [`Self::resolve`] and [`Self::state`] stay consistent with each other
    /// and fixed from now on (for a hot-reloadable resolver: the current snapshot, without allocating).
    fn pin(&self) -> PinnedRouting;

    /// Route like [`Self::resolve`], answering `resolve_dns` lookups from `ips` (already
    /// resolved by the caller) instead of blocking DNS. `None` (the default) means the
    /// resolver does not support this and [`Self::resolve`] must be used; the built-in
    /// resolvers return `Some(router.route_with_ips(..))`.
    fn resolve_with_ips(
        &self,
        req: &RouteRequest<'_>,
        ips: &[IpAddr],
    ) -> Option<Result<RouteDecision, AccessDenied>> {
        let _ = (req, ips);
        None
    }
}

/// Route `req` through `resolver`, resolving the hostname asynchronously first when a
/// `resolve_dns` rule for its inbound protocol could need it.
///
/// When [`Router::needs_dns`] holds for the resolver's snapshot and `req.host` is not an IP
/// literal, the host is looked up with [`tokio::net::lookup_host`], bounded by
/// `dns_timeout` (a failure or timeout yields no addresses, like the blocking
/// [`crate::router::SystemResolver`]), and the result is handed to
/// [`RouteResolver::resolve_with_ips`]. Otherwise, or when the resolver does not support
/// pre-resolved addresses, this is [`RouteResolver::resolve`]. Results are never cached.
pub async fn resolve_route_async(
    resolver: &dyn RouteResolver,
    req: &RouteRequest<'_>,
    dns_timeout: Duration,
) -> Result<RouteDecision, AccessDenied> {
    if !resolver.state().router.needs_dns(req.inbound) || is_ip_literal(req.host) {
        return resolver.resolve(req);
    }
    let host = crate::router::normalize_host(req.host);
    let ips: Vec<IpAddr> = match tokio::time::timeout(
        dns_timeout,
        tokio::net::lookup_host((host.as_str(), req.port)),
    )
    .await
    {
        Ok(Ok(addrs)) => addrs.map(|a| a.ip()).collect(),
        _ => Vec::new(),
    };
    resolver
        .resolve_with_ips(req, &ips)
        .unwrap_or_else(|| resolver.resolve(req))
}

/// Whether `host` (brackets tolerated) is an IP literal.
fn is_ip_literal(host: &str) -> bool {
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    host.parse::<IpAddr>().is_ok()
}

/// A routing view fixed when it was pinned ([`RouteResolver::pin`]): its `resolve` and
/// `state` stay consistent with each other.
#[derive(Clone, Debug)]
pub enum PinnedRouting {
    /// One snapshot of a built-in resolver; pinning only clones the `Arc`.
    State(Arc<RoutingState>),
    /// A custom resolver's own pinned view.
    Custom(Arc<dyn RouteResolver>),
}

impl RouteResolver for PinnedRouting {
    fn resolve(&self, req: &RouteRequest<'_>) -> Result<RouteDecision, AccessDenied> {
        match self {
            PinnedRouting::State(s) => s.router.route(req),
            PinnedRouting::Custom(r) => r.resolve(req),
        }
    }

    fn state(&self) -> Arc<RoutingState> {
        match self {
            PinnedRouting::State(s) => Arc::clone(s),
            PinnedRouting::Custom(r) => r.state(),
        }
    }

    fn pin(&self) -> PinnedRouting {
        self.clone()
    }

    fn resolve_with_ips(
        &self,
        req: &RouteRequest<'_>,
        ips: &[IpAddr],
    ) -> Option<Result<RouteDecision, AccessDenied>> {
        match self {
            PinnedRouting::State(s) => Some(s.router.route_with_ips(req, ips)),
            PinnedRouting::Custom(r) => r.resolve_with_ips(req, ips),
        }
    }
}

impl RouteResolver for RoutingState {
    fn resolve(&self, req: &RouteRequest<'_>) -> Result<RouteDecision, AccessDenied> {
        self.router.route(req)
    }

    fn state(&self) -> Arc<RoutingState> {
        Arc::new(self.clone())
    }

    fn pin(&self) -> PinnedRouting {
        PinnedRouting::State(Arc::new(self.clone()))
    }

    fn resolve_with_ips(
        &self,
        req: &RouteRequest<'_>,
        ips: &[IpAddr],
    ) -> Option<Result<RouteDecision, AccessDenied>> {
        Some(self.router.route_with_ips(req, ips))
    }
}

impl RouteResolver for ArcSwap<RoutingState> {
    fn resolve(&self, req: &RouteRequest<'_>) -> Result<RouteDecision, AccessDenied> {
        self.load().router.route(req)
    }

    fn state(&self) -> Arc<RoutingState> {
        self.load_full()
    }

    fn pin(&self) -> PinnedRouting {
        PinnedRouting::State(self.load_full())
    }

    fn resolve_with_ips(
        &self,
        req: &RouteRequest<'_>,
        ips: &[IpAddr],
    ) -> Option<Result<RouteDecision, AccessDenied>> {
        Some(self.load().router.route_with_ips(req, ips))
    }
}

impl RouteResolver for SharedRouting {
    fn resolve(&self, req: &RouteRequest<'_>) -> Result<RouteDecision, AccessDenied> {
        self.as_ref().resolve(req)
    }

    fn state(&self) -> Arc<RoutingState> {
        self.as_ref().state()
    }

    fn pin(&self) -> PinnedRouting {
        self.as_ref().pin()
    }

    fn resolve_with_ips(
        &self,
        req: &RouteRequest<'_>,
        ips: &[IpAddr],
    ) -> Option<Result<RouteDecision, AccessDenied>> {
        self.as_ref().resolve_with_ips(req, ips)
    }
}

impl RoutingState {
    /// A state with no absolute-form forward proxies, the default connect timeout, default
    /// keepalive, and no filter.
    pub fn new(router: Router, registry: ProfileRegistry) -> Self {
        Self {
            router: Arc::new(router),
            registry: Arc::new(registry),
            forward_proxies: Arc::new(BTreeMap::new()),
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            keepalive: Some(KeepaliveSettings::DEFAULT),
            filter: None,
            config_generation: 0,
            counters: RoutingCounters::new(),
        }
    }

    /// Compile the router and every upstream dialer from a validated [`RoutingInput`]. The
    /// global destination filter (if any) is enforced by the router on the target name and
    /// by `direct` dials on every resolved IP.
    pub fn from_input(
        input: &RoutingInput,
        opts: DialerOptions,
    ) -> Result<Self, RoutingSetupError> {
        let router = Router::from_input(input)?;
        Self::from_router(router, input, opts)
    }

    /// Build the state around an already compiled `router` (for example from
    /// [`RoutingInput::compile`]): the same registry, forward proxies, timeout, keepalive,
    /// and filter as [`Self::from_input`], without compiling the rules again.
    pub fn from_router(
        router: Router,
        input: &RoutingInput,
        opts: DialerOptions,
    ) -> Result<Self, RoutingSetupError> {
        let opts = DialerOptions {
            keepalive: input.keepalive,
            filter: opts.filter.or_else(|| input.filter.clone().map(Arc::new)),
            ..opts
        };
        let profiles = input.profiles_with_builtins();
        let registry = ProfileRegistry::from_profiles(&profiles, &opts)?;
        let mut forward = BTreeMap::new();
        for (name, profile) in &profiles {
            if let Some(d) = forward_proxy_for_profile(name, profile, &opts)? {
                forward.insert(name.clone(), d);
            }
        }
        Ok(Self {
            router: Arc::new(router),
            registry: Arc::new(registry),
            forward_proxies: Arc::new(forward),
            connect_timeout: input.connect_timeout,
            keepalive: opts.keepalive,
            filter: opts.filter,
            config_generation: 0,
            counters: RoutingCounters::new(),
        })
    }

    /// Register `dialer` as the absolute-form forward proxy for profile `name`.
    pub fn with_forward_proxy(
        mut self,
        name: impl Into<String>,
        dialer: HttpConnectDialer,
    ) -> Self {
        Arc::make_mut(&mut self.forward_proxies).insert(name.into(), dialer);
        self
    }

    /// Register (or replace) the dialer for the `external` profile `name` in this
    /// snapshot. Prefer [`DialerOptions::with_external`] with [`Self::from_input`], which
    /// also validates that every declared `external` profile has a dialer.
    pub fn with_external(
        mut self,
        name: impl Into<String>,
        dialer: Arc<dyn crate::upstream::UpstreamDialer>,
    ) -> Self {
        Arc::make_mut(&mut self.registry).insert(name, dialer);
        self
    }

    /// Override the per-attempt upstream connect timeout.
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Set the generation number of this snapshot.
    pub fn with_generation(mut self, generation: u64) -> Self {
        self.config_generation = generation;
        self
    }

    /// Share `counters` (e.g. the previous snapshot's on reload) instead of fresh ones.
    pub fn with_counters(mut self, counters: RoutingCounters) -> Self {
        self.counters = counters;
        self
    }

    /// On reload: share `previous`'s counters, keeping only those that still describe this
    /// configuration. Counters of removed rules and of profiles neither this router nor this
    /// registry knows are dropped, and an unnamed rule (labelled by position, such as
    /// `[routing] rule #3`) starts from zero when the rule at that position changed, so it
    /// does not inherit another rule's totals. Named rules and the table-default label keep
    /// their counters. Requests in flight at the swap still finish on their own counters.
    pub fn with_counters_from(mut self, previous: &RoutingState) -> Self {
        let old = previous.router.rule_labels();
        let new = self.router.rule_labels();
        let router = Arc::clone(&self.router);
        let registry = Arc::clone(&self.registry);
        previous.counters.retain(
            |label| {
                label == crate::router::DEFAULT_RULE_LABEL
                    || new.get(label).is_some_and(|&(fp, unnamed)| {
                        !unnamed || old.get(label).is_none_or(|&(old_fp, _)| old_fp == fp)
                    })
            },
            |profile| router.profile(profile).is_some() || registry.get(profile).is_some(),
        );
        self.counters = previous.counters.clone();
        self
    }

    /// Live traffic counters of this snapshot.
    pub fn counters(&self) -> &RoutingCounters {
        &self.counters
    }

    /// Current counters of profile `name` (`None` until it has served traffic).
    pub fn profile_traffic(&self, name: &str) -> Option<TrafficSnapshot> {
        self.counters.profile(name)
    }

    /// Current counters of the rule labelled `label` (`None` until it has matched).
    pub fn rule_traffic(&self, label: &str) -> Option<TrafficSnapshot> {
        self.counters.rule(label)
    }

    /// Profile name counted for `decision` when `attempt` served it, or the first target's
    /// when no attempt succeeded.
    pub(crate) fn counted_profile(decision: &RouteDecision, attempt: Option<usize>) -> String {
        attempt
            .and_then(|i| decision.targets.get(i))
            .or_else(|| decision.targets.first())
            .map(|t| t.profile.clone())
            .unwrap_or_default()
    }

    /// Wrap into a [`SharedRouting`] handle.
    pub fn shared(self) -> SharedRouting {
        Arc::new(ArcSwap::from_pointee(self))
    }

    /// Redacted upstream of the first target of `decision` (for logs when every dial
    /// failed or the route was refused).
    pub fn first_upstream(&self, decision: &RouteDecision) -> String {
        decision
            .targets
            .first()
            .and_then(|t| self.registry.get(&t.profile))
            .map(|d| d.redacted_upstream())
            .unwrap_or_default()
    }
}

/// Build the absolute-form forward proxy dialer for an `http` / `https` profile (`None` for
/// every other type). Mirrors [`crate::upstream::dialer_for_profile`].
fn forward_proxy_for_profile(
    name: &str,
    profile: &ProfileConfig,
    opts: &DialerOptions,
) -> Result<Option<HttpConnectDialer>, UpstreamError> {
    if !matches!(profile.kind, ProfileType::Http | ProfileType::Https) {
        return Ok(None);
    }
    let (Some(host), Some(port)) = (&profile.host, profile.port) else {
        return Err(UpstreamError::Profile {
            profile: name.to_string(),
            message: format!("type `{}` requires host and port", profile.kind),
        });
    };
    let password = profile.resolve_password(name)?;
    let credentials = match (&profile.username, password) {
        (Some(u), p) => Some((u.clone(), p.unwrap_or_default())),
        (None, Some(p)) => Some((String::new(), p)),
        (None, None) => None,
    };
    let dialer = if profile.kind == ProfileType::Https {
        let tls = TlsOptions {
            insecure_skip_verify: profile.tls_insecure_skip_verify,
            roots: opts.tls_roots.clone(),
        };
        HttpConnectDialer::https(host.clone(), port, &tls).map_err(|e| UpstreamError::Profile {
            profile: name.to_string(),
            message: format!("TLS setup failed: {e}"),
        })?
    } else {
        HttpConnectDialer::http(host.clone(), port)
    };
    Ok(Some(
        dialer
            .with_credentials(credentials)
            .with_tcp_keepalive(opts.keepalive),
    ))
}

/// Historical name of [`RoutingState`] (one immutable routing snapshot).
pub type RuntimeConfig = RoutingState;
/// Historical name of [`SharedRouting`].
pub type SharedRuntime = SharedRouting;

#[cfg(test)]
pub(crate) mod test_support {
    //! Build a [`RoutingInput`] from a TOML snippet in unit tests (mirrors how the CLIs
    //! deserialize `[profiles.*]` and `[routing]`, plus the listener keys that drive
    //! self-loop detection).

    use super::*;

    #[derive(Debug, Default, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TestFile {
        bind: Option<IpAddr>,
        http_port: Option<u16>,
        socks_port: Option<u16>,
        #[serde(default)]
        filter: TestFilter,
        #[serde(default)]
        profiles: BTreeMap<String, ProfileConfig>,
        #[serde(default)]
        routing: RoutingConfig,
    }

    #[derive(Debug, Default, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TestFilter {
        #[serde(default)]
        allow: Vec<String>,
        #[serde(default)]
        block: Vec<String>,
    }

    fn rules(raw: &[String]) -> Vec<crate::filter::FilterRule> {
        raw.iter().map(|s| s.parse().unwrap()).collect()
    }

    /// Parse `text` into a [`RoutingInput`] whose listeners default to `127.0.0.1:3128`
    /// (HTTP) and `127.0.0.1:1080` (SOCKS); a port of `0` disables that listener. A
    /// `[filter]` table with `allow` / `block` lists sets the global destination filter.
    pub(crate) fn input(text: &str) -> RoutingInput {
        let file: TestFile = toml::from_str(text).unwrap();
        let bind = file.bind.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let mut ports: Vec<u16> = [
            file.http_port.unwrap_or(3128),
            file.socks_port.unwrap_or(1080),
        ]
        .into_iter()
        .filter(|p| *p > 0)
        .collect();
        ports.dedup();
        let filter = HostFilter::from_lists(rules(&file.filter.allow), rules(&file.filter.block));
        RoutingInput {
            profiles: file.profiles,
            filter,
            routing: file.routing,
            listeners: ports
                .into_iter()
                .map(|p| SocketAddr::new(bind, p))
                .collect(),
            ..RoutingInput::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(text: &str) -> RoutingState {
        RoutingState::from_input(&test_support::input(text), DialerOptions::default()).unwrap()
    }

    const PROFILES: &str = "[profiles.a]\ntype = \"http\"\nhost = \"h\"\nport = 1\n\n[profiles.b]\ntype = \"http\"\nhost = \"h\"\nport = 2\n\n";

    fn rules(rules: &[(&str, &str, &str)]) -> String {
        let mut text = PROFILES.to_string();
        for (name, host, target) in rules {
            text.push_str("[[routing.rules]]\n");
            if !name.is_empty() {
                text.push_str(&format!("name = \"{name}\"\n"));
            }
            text.push_str(&format!("host = \"{host}\"\ntarget = \"{target}\"\n\n"));
        }
        text
    }

    #[test]
    fn with_counters_from_keeps_what_still_exists_and_resets_moved_unnamed_rules() {
        let before = state(&rules(&[
            ("named", "n.example", "a"),
            ("", "x.example", "a"),
            ("", "y.example", "b"),
        ]));
        for (rule, profile) in [
            ("named", "a"),
            ("[routing] rule #2", "a"),
            ("[routing] rule #3", "b"),
            (crate::router::DEFAULT_RULE_LABEL, "direct"),
        ] {
            drop(before.counters.track(rule, profile));
        }

        // Nothing changed: every counter survives.
        let same = state(&rules(&[
            ("named", "n.example", "a"),
            ("", "x.example", "a"),
            ("", "y.example", "b"),
        ]))
        .with_counters_from(&before);
        assert_eq!(
            same.counters, before.counters,
            "the counters are shared, not copied"
        );
        for label in [
            "named",
            "[routing] rule #2",
            "[routing] rule #3",
            crate::router::DEFAULT_RULE_LABEL,
        ] {
            assert!(
                same.counters.rule(label).is_some(),
                "{label} must survive an unchanged reload"
            );
        }
        assert!(same.counters.profile("a").is_some() && same.counters.profile("b").is_some());

        // Profile `b` and rule #3 removed; a new rule inserted at #2 moves `x.example` to #3.
        let text = rules(&[
            ("named", "n.example", "a"),
            ("", "new.example", "a"),
            ("", "x.example", "a"),
        ])
        .replace(
            "[profiles.b]\ntype = \"http\"\nhost = \"h\"\nport = 2\n\n",
            "",
        );
        let after = state(&text).with_counters_from(&same);
        assert!(
            after.counters.rule("named").is_some(),
            "named rules keep their counters"
        );
        assert!(after
            .counters
            .rule(crate::router::DEFAULT_RULE_LABEL)
            .is_some());
        assert!(
            after.counters.rule("[routing] rule #2").is_none(),
            "#2 now holds another rule"
        );
        assert!(
            after.counters.rule("[routing] rule #3").is_none(),
            "#3 now holds another rule"
        );
        assert!(after.counters.profile("a").is_some());
        assert!(after.counters.profile("b").is_none(), "removed profile");
        assert!(
            after.counters.profile("direct").is_some(),
            "built-ins are always known"
        );
    }

    #[test]
    fn inbound_parses_and_displays() {
        for i in Inbound::ALL {
            assert_eq!(i.to_string().parse::<Inbound>().unwrap(), i);
        }
        assert!("ftp".parse::<Inbound>().is_err());
    }

    #[test]
    fn input_validation_reports_profile_and_target_errors() {
        let ok = test_support::input("[profiles.p]\ntype = \"socks5\"\nhost = \"10.0.0.1\"\nport = 1080\n[routing]\ndefault = \"p\"\n");
        assert!(ok.validate().is_ok());
        let missing = test_support::input("[routing]\ndefault = \"ghost\"\n");
        assert!(matches!(
            missing.validate(),
            Err(RoutingError::UnknownProfile { .. })
        ));
        let no_host = test_support::input("[profiles.p]\ntype = \"http\"\nport = 1\n");
        assert!(no_host
            .validate()
            .unwrap_err()
            .to_string()
            .contains("requires `host`"));
        let looped = test_support::input(
            "[profiles.p]\ntype = \"http\"\nhost = \"localhost\"\nport = 3128\n",
        );
        assert!(matches!(
            looped.validate(),
            Err(RoutingError::SelfLoop { .. })
        ));
        let builtins = RoutingInput::default().profiles_with_builtins();
        assert!(builtins.contains_key(PROFILE_DIRECT) && builtins.contains_key(PROFILE_BLOCK));
    }

    #[derive(Debug)]
    struct NullDialer;

    impl crate::upstream::UpstreamDialer for NullDialer {
        fn connect(
            &self,
            _host: &str,
            _port: u16,
            _timeout: Duration,
        ) -> crate::upstream::DialFuture<'_> {
            Box::pin(async { Err(std::io::Error::other("null")) })
        }

        fn redacted_upstream(&self) -> String {
            "external:null".into()
        }
    }

    fn external_input() -> RoutingInput {
        let mut input = test_support::input("[routing]\ndefault = [\"ssh\", \"direct\"]\n");
        input
            .profiles
            .insert("ssh".into(), ProfileConfig::of_kind(ProfileType::External));
        input
    }

    #[test]
    fn external_profile_type_is_api_only() {
        let err = toml::from_str::<ProfileConfig>("type = \"external\"\n").unwrap_err();
        assert!(err.to_string().contains("external"), "{err}");
        assert_eq!(ProfileType::External.to_string(), "external");
        assert!(!ProfileType::External.is_proxy());
    }

    #[test]
    fn routing_state_requires_declared_external_dialers() {
        let input = external_input();
        input.validate().unwrap();
        let err = RoutingState::from_input(&input, DialerOptions::default())
            .unwrap_err()
            .to_string();
        assert!(err.contains("`ssh`") && err.contains("external"), "{err}");

        let opts = DialerOptions::default().with_external("ssh", Arc::new(NullDialer));
        let state = RoutingState::from_input(&input, opts).unwrap();
        assert_eq!(
            state.registry.get("ssh").unwrap().redacted_upstream(),
            "external:null"
        );
        let route = crate::router::RouteRequest {
            inbound: Inbound::Socks,
            host: "a.example",
            port: 22,
            scheme: None,
            url: None,
        };
        let d = state.router.route(&route).unwrap();
        let chain = state.registry.chain_for(&d.targets).unwrap();
        assert_eq!(chain.len(), 2);
        assert_eq!(d.targets[0].kind, ProfileType::External);

        // An undeclared name is still an unknown profile, even with a dialer supplied.
        let mut undeclared = test_support::input("[routing]\ndefault = \"ghost\"\n");
        undeclared.profiles.clear();
        assert!(matches!(
            undeclared.validate(),
            Err(RoutingError::UnknownProfile { .. })
        ));

        // States built by hand take external dialers through the builder.
        let state = RoutingState::new(
            crate::router::Router::from_input(&RoutingInput::default()).unwrap(),
            ProfileRegistry::default(),
        )
        .with_external("ssh", Arc::new(NullDialer));
        assert!(state.registry.get("ssh").is_some());
    }

    #[tokio::test]
    async fn resolve_route_async_resolves_only_for_dns_rules() {
        let input = test_support::input(
            "[profiles.p]\ntype = \"socks5\"\nhost = \"10.0.0.1\"\nport = 1080\n\
             [[routing.rules]]\nname = \"loop\"\ncidr = [\"127.0.0.0/8\", \"::1/128\"]\n\
             resolve_dns = true\ntarget = \"p\"\n",
        );
        let state = RoutingState::from_input(&input, DialerOptions::default()).unwrap();
        assert!(state.router.needs_dns(Inbound::Socks));
        let t = Duration::from_secs(5);
        // A hostname is resolved asynchronously and matched against the CIDR rule.
        let req = RouteRequest::new(Inbound::Socks, "localhost", 80);
        let d = resolve_route_async(&state, &req, t).await.unwrap();
        assert_eq!(d.rule.as_deref(), Some("loop"));
        // IP literals skip DNS and match directly.
        for host in ["127.0.0.1", "[::1]"] {
            let req = RouteRequest::new(Inbound::Socks, host, 80);
            let d = resolve_route_async(&state, &req, t).await.unwrap();
            assert_eq!(d.rule.as_deref(), Some("loop"), "{host}");
        }
        let req = RouteRequest::new(Inbound::Socks, "10.9.9.9", 80);
        let d = resolve_route_async(&state, &req, t).await.unwrap();
        assert_eq!(d.rule, None);
        // Hot-reloadable and pinned resolvers take the same path.
        let shared: SharedRouting = Arc::new(ArcSwap::from_pointee(state.clone()));
        let req = RouteRequest::new(Inbound::Socks, "localhost", 80);
        let d = resolve_route_async(&shared, &req, t).await.unwrap();
        assert_eq!(d.rule.as_deref(), Some("loop"));
        let pinned = shared.pin();
        let d = resolve_route_async(&pinned, &req, t).await.unwrap();
        assert_eq!(d.rule.as_deref(), Some("loop"));
    }

    #[test]
    fn hot_reloadable_pin_is_a_snapshot_without_allocation() {
        let input = test_support::input(
            "[profiles.p]\ntype = \"socks5\"\nhost = \"10.0.0.1\"\nport = 1080\n\
             [[routing.rules]]\nname = \"loop\"\ncidr = [\"127.0.0.0/8\", \"::1/128\"]\n\
             resolve_dns = true\ntarget = \"p\"\n",
        );
        let state = RoutingState::from_input(&input, DialerOptions::default())
            .unwrap()
            .with_generation(1);
        let shared: SharedRouting = Arc::new(ArcSwap::from_pointee(state.clone()));

        // Pinning a hot-reloadable resolver snapshots the current state without allocating a
        // new Arc: the pinned snapshot is the one `load_full` currently returns.
        assert!(matches!(
            shared.pin(),
            PinnedRouting::State(ref s) if Arc::ptr_eq(s, &shared.load_full())
        ));

        // A pin taken before a reload keeps the snapshot it was made from.
        let before = shared.pin();
        assert_eq!(before.state().config_generation, 1);

        // The live handle follows the reload; a fresh pin sees the new generation.
        shared.store(Arc::new(
            RoutingState::from_input(&RoutingInput::default(), DialerOptions::default())
                .unwrap()
                .with_generation(2),
        ));
        assert_eq!(before.state().config_generation, 1);
        assert_eq!(shared.pin().state().config_generation, 2);
    }

    #[tokio::test]
    async fn resolve_route_async_falls_back_to_resolve_for_custom_resolvers() {
        #[derive(Debug)]
        struct Custom(Arc<RoutingState>);
        impl RouteResolver for Custom {
            fn resolve(&self, _req: &RouteRequest<'_>) -> Result<RouteDecision, AccessDenied> {
                let mut d = self
                    .0
                    .router
                    .route(&RouteRequest::new(Inbound::Socks, "x", 1))?;
                d.rule = Some("custom".into());
                Ok(d)
            }
            fn state(&self) -> Arc<RoutingState> {
                Arc::clone(&self.0)
            }
            fn pin(&self) -> PinnedRouting {
                PinnedRouting::Custom(Arc::new(Custom(Arc::clone(&self.0))))
            }
        }
        let input = test_support::input(
            "[[routing.rules]]\ncidr = \"127.0.0.0/8\"\nresolve_dns = true\ntarget = \"direct\"\n",
        );
        let state = RoutingState::from_input(&input, DialerOptions::default()).unwrap();
        let custom = Custom(Arc::new(state));
        let req = RouteRequest::new(Inbound::Http, "localhost", 80);
        let d = resolve_route_async(&custom, &req, Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(d.rule.as_deref(), Some("custom"));
    }

    #[test]
    fn serialize_round_trips_every_field() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct File {
            #[serde(default)]
            profiles: BTreeMap<String, ProfileConfig>,
            routing: RoutingConfig,
        }

        let raw = r#"
[profiles.corp]
type = "https"
host = "proxy.corp.local"
port = 8443
username = "alice"
password_env = "CORP_PASS"
bypass = ["localhost", "127.0.0.1"]
tls_insecure_skip_verify = true

[profiles.split]
type = "composite"
http_proxy = "corp"
fallback_proxy = "direct"

[routing]
default = ["corp", "direct"]
resolve_dns = true

[[routing.rules]]
name = "all-fields"
inbound = "http"
host = ["example.com", "example.org"]
host_wildcard = "*.corp.local"
host_regex = "^api\\."
cidr = "10.0.0.0/8"
ip = "127.0.0.1"
port = [22, "8000-8080"]
host_levels = { min = 1, max = 3 }
bypass = "internal.local"
weekday = ["mon", "fri"]
time = "09:00-17:00"
url_wildcard = "*://example.com/api/*"
url_regex = "^https://example\\.com/"
keyword = "secret"
match_all = true
disabled = true
resolve_dns = true
bypass_mitm = true
target = "corp"

[routing.http]
inherit = true
"#;

        let parsed: File = toml::from_str(raw).unwrap();
        let encoded = toml::to_string(&parsed).unwrap();
        let reparsed: File = toml::from_str(&encoded).unwrap();
        assert_eq!(parsed, reparsed);
    }

    #[test]
    fn serialize_omits_defaults() {
        let routing = RoutingConfig {
            rules: vec![RuleConfig {
                name: None,
                inbound: None,
                host: None,
                host_wildcard: None,
                host_regex: None,
                cidr: None,
                ip: None,
                port: None,
                host_levels: None,
                bypass: None,
                weekday: None,
                time: None,
                url_wildcard: None,
                url_regex: None,
                keyword: None,
                match_all: false,
                disabled: false,
                resolve_dns: None,
                bypass_mitm: false,
                target: OneOrMany::One(PROFILE_DIRECT.to_string()),
            }],
            ..RoutingConfig::default()
        };

        let encoded = toml::to_string(&routing).unwrap();
        assert!(encoded.contains("target = \"direct\""), "{encoded}");
        for forbidden in [
            "match_all",
            "disabled",
            "bypass_mitm",
            "name",
            "resolve_dns",
            "http",
            "socks",
        ] {
            assert!(
                !encoded.contains(forbidden),
                "unexpected `{forbidden}` in:\n{encoded}"
            );
        }
    }

    #[test]
    fn compile_matches_validate() {
        for text in [
            "[profiles.p]\ntype = \"http\"\nhost = \"10.0.0.1\"\nport = 3128\n[routing]\ndefault = \"p\"\n",
            "[routing]\ndefault = \"ghost\"\n",
            "[profiles.p]\ntype = \"http\"\nport = 1\n",
            "[[routing.http.rules]]\nhost_regex = \"(\"\ntarget = \"direct\"\n",
        ] {
            let input = test_support::input(text);
            assert_eq!(
                input.validate().map_err(|e| e.to_string()),
                input.compile().map(|_| ()).map_err(|e| e.to_string()),
                "{text}"
            );
        }
    }

    #[test]
    fn from_router_matches_from_input() {
        let input = test_support::input(
            "[profiles.p]\ntype = \"http\"\nhost = \"10.0.0.1\"\nport = 3128\n\
                 [profiles.s]\ntype = \"https\"\nhost = \"proxy.example\"\nport = 443\n\
                 [routing]\ndefault = \"p\"\n",
        );
        let a = RoutingState::from_input(&input, DialerOptions::default()).unwrap();
        let b =
            RoutingState::from_router(input.compile().unwrap(), &input, DialerOptions::default())
                .unwrap();
        let keys = |s: &RoutingState| s.forward_proxies.keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys(&a), vec!["p".to_string(), "s".to_string()]);
        assert_eq!(keys(&a), keys(&b));
        assert_eq!(a.connect_timeout, b.connect_timeout);
        assert_eq!(a.keepalive, b.keepalive);
        assert_eq!(a.filter.is_some(), b.filter.is_some());
        assert_eq!(a.router.profile_count(), b.router.profile_count());
    }
}
