//! The family-wide command-line flags, declared once for the three CLIs.
//!
//! [`shared_cli_flags!`](crate::shared_cli_flags) expands in the calling crate against that
//! crate's own `clap` (the engine has no `clap` dependency). It defines four `clap::Args`
//! structs, one per run of shared flags in the CLIs' `--help` order, so each CLI flattens
//! them where those runs sit among its own flags and the help output keeps its order:
//!
//! | Struct | Flags |
//! | :--- | :--- |
//! | `SharedConfigFlag` | `--config` (global) |
//! | `SharedListenFlags` | `--bind`, `--http-port`, `--socks-port` |
//! | `SharedConnectionFlags` | `--max-connections`, `--tcp-keepalive`, `--tcp-keepalive-interval`, `--tcp-keepalive-retries`, `--allow`, `--block` |
//! | `SharedMitmLogFlags` | `--mitm-ca-cert` … `--mitm-insecure`, `--socks-block-web`, `--error-page`, `--log-level`, `--log-format`, `--http-access-log`, `--socks-log` |
//!
//! Every flag reads the environment variable `<env_prefix><FLAG>` (upper case, `-` → `_`).

use std::time::Duration;

/// Parse a duration flag value (`30s`, `1h`, `1500ms`), as `humantime` does.
pub fn parse_duration(value: &str) -> Result<Duration, humantime::DurationError> {
    humantime::parse_duration(value)
}

/// Define the family-wide CLI flag structs in the calling module (see
/// [`cli_support::flags`](crate::cli_support::flags)).
///
/// `env_prefix` is the CLI's environment-variable prefix, for example `"RUSTY_CONDUIT_"`.
/// Add `reverse_proxy = true` for a CLI with a reverse proxy (`rusty-conduit-ssh`): the
/// `--tcp-keepalive`, `--allow`, and `--block` help texts then name the forward proxy.
///
/// The calling crate must depend on `clap` 4 with the `derive` and `env` features.
///
/// ```ignore
/// rusty_conduit_engine::shared_cli_flags!(env_prefix = "RUSTY_CONDUIT_");
///
/// #[derive(clap::Parser)]
/// struct CliArgs {
///     #[command(flatten)]
///     config: SharedConfigFlag,
///     #[command(flatten)]
///     listen: SharedListenFlags,
///     // ... the CLI's own flags ...
/// }
/// ```
#[macro_export]
macro_rules! shared_cli_flags {
    (env_prefix = $prefix:literal $(,)?) => {
        $crate::shared_cli_flags!(
            @emit $prefix,
            "Idle time before TCP keepalive probes start on client and upstream sockets, 0 = disabled [default: 60s]",
            "Allowlist of destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. When combined with --block, serves as exceptions to the blocklist",
            "Blocklist of destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. Combine with --allow to carve out exceptions"
        );
    };
    (env_prefix = $prefix:literal, reverse_proxy = true $(,)?) => {
        $crate::shared_cli_flags!(
            @emit $prefix,
            "Idle time before TCP keepalive probes start on forward and reverse client and upstream sockets, 0 = disabled [default: 60s]",
            "Allowlist of destinations for the forward proxy (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. When combined with --block, serves as exceptions to the blocklist",
            "Blocklist of destinations for the forward proxy (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. Combine with --allow to carve out exceptions"
        );
    };
    (@emit $prefix:literal, $keepalive_help:literal, $allow_help:literal, $block_help:literal) => {
        /// `--config` (see `rusty_conduit_engine::shared_cli_flags!`).
        #[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::default::Default, ::clap::Args)]
        pub struct SharedConfigFlag {
            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "CONFIG"),
                global = true,
                help = "Optional TOML configuration file path"
            )]
            pub config: Option<::std::path::PathBuf>,
        }

        /// `--bind`, `--http-port`, `--socks-port` (see `rusty_conduit_engine::shared_cli_flags!`).
        #[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::default::Default, ::clap::Args)]
        pub struct SharedListenFlags {
            #[arg(
                long,
                value_name = "IP",
                env = concat!($prefix, "BIND"),
                help = "IPv4 or IPv6 address to bind listeners to [default: 127.0.0.1]"
            )]
            pub bind: Option<::std::net::IpAddr>,

            #[arg(
                long,
                value_name = "PORT",
                env = concat!($prefix, "HTTP_PORT"),
                help = "HTTP/HTTPS proxy port, 0 to disable [default: 3128]"
            )]
            pub http_port: Option<u16>,

            #[arg(
                long,
                value_name = "PORT",
                env = concat!($prefix, "SOCKS_PORT"),
                help = "SOCKS4/4a/5 proxy port, 0 to disable [default: 1080]"
            )]
            pub socks_port: Option<u16>,
        }

        /// `--max-connections`, the TCP keepalive flags, `--allow`, `--block` (see
        /// `rusty_conduit_engine::shared_cli_flags!`).
        #[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::default::Default, ::clap::Args)]
        pub struct SharedConnectionFlags {
            #[arg(
                long,
                value_name = "N",
                env = concat!($prefix, "MAX_CONNECTIONS"),
                help = "Maximum concurrent client connections; excess connections are closed immediately, 0 = unlimited [default: 4096]"
            )]
            pub max_connections: Option<usize>,

            #[arg(
                long,
                value_name = "DURATION",
                env = concat!($prefix, "TCP_KEEPALIVE"),
                value_parser = $crate::cli_support::flags::parse_duration,
                help = $keepalive_help
            )]
            pub tcp_keepalive: Option<::std::time::Duration>,

            #[arg(
                long,
                value_name = "DURATION",
                env = concat!($prefix, "TCP_KEEPALIVE_INTERVAL"),
                value_parser = $crate::cli_support::flags::parse_duration,
                help = "Time between unanswered TCP keepalive probes [default: 10s]"
            )]
            pub tcp_keepalive_interval: Option<::std::time::Duration>,

            #[arg(
                long,
                value_name = "N",
                env = concat!($prefix, "TCP_KEEPALIVE_RETRIES"),
                help = "Unanswered TCP keepalive probes before the connection is closed [default: 5]"
            )]
            pub tcp_keepalive_retries: Option<u32>,

            #[arg(
                long,
                value_name = "RULE",
                value_delimiter = ',',
                env = concat!($prefix, "ALLOW"),
                help = $allow_help
            )]
            pub allow: Vec<$crate::filter::FilterRule>,

            #[arg(
                long,
                value_name = "RULE",
                value_delimiter = ',',
                env = concat!($prefix, "BLOCK"),
                help = $block_help
            )]
            pub block: Vec<$crate::filter::FilterRule>,
        }

        /// The MITM, error-page, and logging flags (see
        /// `rusty_conduit_engine::shared_cli_flags!`). `Debug` redacts the CA passphrase.
        #[derive(::std::clone::Clone, ::std::default::Default, ::clap::Args)]
        pub struct SharedMitmLogFlags {
            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "MITM_CA_CERT"),
                help = "Path to PEM-encoded CA certificate (enables MITM together with --mitm-ca-key)"
            )]
            pub mitm_ca_cert: Option<::std::path::PathBuf>,

            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "MITM_CA_KEY"),
                help = "Path to PEM-encoded CA private key"
            )]
            pub mitm_ca_key: Option<::std::path::PathBuf>,

            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "MITM_CA_P12"),
                help = "Path to PKCS#12 (.p12/.pfx) CA bundle (enables MITM)"
            )]
            pub mitm_ca_p12: Option<::std::path::PathBuf>,

            #[arg(
                long,
                value_name = "STR",
                env = concat!($prefix, "MITM_CA_PASSPHRASE"),
                hide_env_values = true,
                help = "Passphrase for the PKCS#12 bundle or encrypted PEM key (prefer the env var or a passphrase file)"
            )]
            pub mitm_ca_passphrase: Option<::std::string::String>,

            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "MITM_CA_PASSPHRASE_FILE"),
                help = "File containing the CA passphrase (trailing newline is trimmed)"
            )]
            pub mitm_ca_passphrase_file: Option<::std::path::PathBuf>,

            #[arg(
                long,
                value_name = "DURATION",
                env = concat!($prefix, "MITM_CERT_TTL"),
                value_parser = $crate::cli_support::flags::parse_duration,
                help = "In-memory TTL for generated MITM leaf certs, e.g. 30m, 1h, 3600s [default: 1h]"
            )]
            pub mitm_cert_ttl: Option<::std::time::Duration>,

            #[arg(
                long,
                value_name = "N",
                env = concat!($prefix, "MITM_CERT_CACHE_MAX_ENTRIES"),
                help = "Maximum cached MITM leaf certificates; expired then oldest entries are evicted, 0 = unlimited [default: 10240]"
            )]
            pub mitm_cert_cache_max_entries: Option<usize>,

            #[arg(
                long = "mitm-insecure-host",
                value_name = "RULE",
                value_delimiter = ',',
                env = concat!($prefix, "MITM_INSECURE_HOST"),
                help = "Accept invalid/self-signed upstream TLS certificates under MITM for matching destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated"
            )]
            pub mitm_insecure_host: Vec<::std::string::String>,

            #[arg(
                long = "mitm-bypass-host",
                value_name = "RULE",
                value_delimiter = ',',
                env = concat!($prefix, "MITM_BYPASS_HOST"),
                help = "Exclude matching destinations (IP, CIDR, FQDN, or *.domain) from MITM interception: they get an opaque CONNECT tunnel instead; repeatable or comma-separated"
            )]
            pub mitm_bypass_host: Vec<::std::string::String>,

            #[arg(
                long = "mitm-insecure",
                env = concat!($prefix, "MITM_INSECURE"),
                action = ::clap::ArgAction::SetTrue,
                value_parser = ::clap::builder::BoolishValueParser::new(),
                help = "UNSAFE blind trust: skip upstream TLS certificate verification for ALL MITM targets"
            )]
            pub mitm_insecure: bool,

            #[arg(
                long,
                env = concat!($prefix, "SOCKS_BLOCK_WEB"),
                action = ::clap::ArgAction::SetTrue,
                value_parser = ::clap::builder::BoolishValueParser::new(),
                help = "Reject HTTP/HTTPS traffic over SOCKS4/4a/5 (works with or without MITM)"
            )]
            pub socks_block_web: bool,

            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "ERROR_PAGE"),
                help = "HTML template file for proxy-generated HTTP error pages (placeholders: {{status}}, {{reason}}, {{message}}, {{target}}) [default: built-in page]"
            )]
            pub error_page: Option<::std::path::PathBuf>,

            #[arg(
                long,
                value_name = "LEVEL",
                env = concat!($prefix, "LOG_LEVEL"),
                help = "Log level: QUIET, FATAL, ERROR, INFO, DEBUG, VERBOSE (case-insensitive) [default: INFO]"
            )]
            pub log_level: Option<$crate::logging::LogLevel>,

            #[arg(
                long,
                value_name = "FMT",
                env = concat!($prefix, "LOG_FORMAT"),
                help = "Access/SOCKS log format: text (logfmt) or json (NDJSON) [default: text]"
            )]
            pub log_format: Option<$crate::logging::LogFormat>,

            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "HTTP_ACCESS_LOG"),
                help = "Optional file path for HTTP/HTTPS access logs"
            )]
            pub http_access_log: Option<::std::path::PathBuf>,

            #[arg(
                long,
                value_name = "PATH",
                env = concat!($prefix, "SOCKS_LOG"),
                help = "Optional file path for SOCKS4/4a/5 connection logs"
            )]
            pub socks_log: Option<::std::path::PathBuf>,
        }

        impl ::std::fmt::Debug for SharedMitmLogFlags {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.debug_struct("SharedMitmLogFlags")
                    .field("mitm_ca_cert", &self.mitm_ca_cert)
                    .field("mitm_ca_key", &self.mitm_ca_key)
                    .field("mitm_ca_p12", &self.mitm_ca_p12)
                    .field(
                        "mitm_ca_passphrase",
                        &self.mitm_ca_passphrase.as_ref().map(|_| "<redacted>"),
                    )
                    .field("mitm_ca_passphrase_file", &self.mitm_ca_passphrase_file)
                    .field("mitm_cert_ttl", &self.mitm_cert_ttl)
                    .field("mitm_cert_cache_max_entries", &self.mitm_cert_cache_max_entries)
                    .field("mitm_insecure_host", &self.mitm_insecure_host)
                    .field("mitm_bypass_host", &self.mitm_bypass_host)
                    .field("mitm_insecure", &self.mitm_insecure)
                    .field("socks_block_web", &self.socks_block_web)
                    .field("error_page", &self.error_page)
                    .field("log_level", &self.log_level)
                    .field("log_format", &self.log_format)
                    .field("http_access_log", &self.http_access_log)
                    .field("socks_log", &self.socks_log)
                    .finish()
            }
        }
    };
}
