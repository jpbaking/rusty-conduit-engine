//! `shared_cli_flags!` expanded the way each CLI expands it must declare exactly the flags
//! their `tests/cli_contract.rs` lock: names, value names, env vars, help texts, order.
#![cfg(feature = "cli-support")]

use clap::{Command, CommandFactory};

/// (long flag, value name, rendered help), copied from the CLIs' `SHARED_FLAGS`.
const SHARED_FLAGS: &[(&str, Option<&str>, &str)] = &[
    ("config", Some("PATH"), "Optional TOML configuration file path"),
    ("bind", Some("IP"), "IPv4 or IPv6 address to bind listeners to [default: 127.0.0.1]"),
    ("http-port", Some("PORT"), "HTTP/HTTPS proxy port, 0 to disable [default: 3128]"),
    ("socks-port", Some("PORT"), "SOCKS4/4a/5 proxy port, 0 to disable [default: 1080]"),
    ("max-connections", Some("N"), "Maximum concurrent client connections; excess connections are closed immediately, 0 = unlimited [default: 4096]"),
    ("tcp-keepalive", Some("DURATION"), "Idle time before TCP keepalive probes start on client and upstream sockets, 0 = disabled [default: 60s]"),
    ("tcp-keepalive-interval", Some("DURATION"), "Time between unanswered TCP keepalive probes [default: 10s]"),
    ("tcp-keepalive-retries", Some("N"), "Unanswered TCP keepalive probes before the connection is closed [default: 5]"),
    ("allow", Some("RULE"), "Allowlist of destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. When combined with --block, serves as exceptions to the blocklist"),
    ("block", Some("RULE"), "Blocklist of destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. Combine with --allow to carve out exceptions"),
    ("mitm-ca-cert", Some("PATH"), "Path to PEM-encoded CA certificate (enables MITM together with --mitm-ca-key)"),
    ("mitm-ca-key", Some("PATH"), "Path to PEM-encoded CA private key"),
    ("mitm-ca-p12", Some("PATH"), "Path to PKCS#12 (.p12/.pfx) CA bundle (enables MITM)"),
    ("mitm-ca-passphrase", Some("STR"), "Passphrase for the PKCS#12 bundle or encrypted PEM key (prefer the env var or a passphrase file)"),
    ("mitm-ca-passphrase-file", Some("PATH"), "File containing the CA passphrase (trailing newline is trimmed)"),
    ("mitm-cert-ttl", Some("DURATION"), "In-memory TTL for generated MITM leaf certs, e.g. 30m, 1h, 3600s [default: 1h]"),
    ("mitm-cert-cache-max-entries", Some("N"), "Maximum cached MITM leaf certificates; expired then oldest entries are evicted, 0 = unlimited [default: 10240]"),
    ("mitm-insecure-host", Some("RULE"), "Accept invalid/self-signed upstream TLS certificates under MITM for matching destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated"),
    ("mitm-bypass-host", Some("RULE"), "Exclude matching destinations (IP, CIDR, FQDN, or *.domain) from MITM interception: they get an opaque CONNECT tunnel instead; repeatable or comma-separated"),
    ("mitm-insecure", None, "UNSAFE blind trust: skip upstream TLS certificate verification for ALL MITM targets"),
    ("socks-block-web", None, "Reject HTTP/HTTPS traffic over SOCKS4/4a/5 (works with or without MITM)"),
    ("error-page", Some("PATH"), "HTML template file for proxy-generated HTTP error pages (placeholders: {{status}}, {{reason}}, {{message}}, {{target}}) [default: built-in page]"),
    ("log-level", Some("LEVEL"), "Log level: QUIET, FATAL, ERROR, INFO, DEBUG, VERBOSE (case-insensitive) [default: INFO]"),
    ("log-format", Some("FMT"), "Access/SOCKS log format: text (logfmt) or json (NDJSON) [default: text]"),
    ("http-access-log", Some("PATH"), "Optional file path for HTTP/HTTPS access logs"),
    ("socks-log", Some("PATH"), "Optional file path for SOCKS4/4a/5 connection logs"),
];

/// The same table for `rusty-conduit-ssh` (`reverse_proxy = true`).
const SSH_SHARED_FLAGS: &[(&str, Option<&str>, &str)] = &[
    ("config", Some("PATH"), "Optional TOML configuration file path"),
    ("bind", Some("IP"), "IPv4 or IPv6 address to bind listeners to [default: 127.0.0.1]"),
    ("http-port", Some("PORT"), "HTTP/HTTPS proxy port, 0 to disable [default: 3128]"),
    ("socks-port", Some("PORT"), "SOCKS4/4a/5 proxy port, 0 to disable [default: 1080]"),
    ("max-connections", Some("N"), "Maximum concurrent client connections; excess connections are closed immediately, 0 = unlimited [default: 4096]"),
    ("tcp-keepalive", Some("DURATION"), "Idle time before TCP keepalive probes start on forward and reverse client and upstream sockets, 0 = disabled [default: 60s]"),
    ("tcp-keepalive-interval", Some("DURATION"), "Time between unanswered TCP keepalive probes [default: 10s]"),
    ("tcp-keepalive-retries", Some("N"), "Unanswered TCP keepalive probes before the connection is closed [default: 5]"),
    ("allow", Some("RULE"), "Allowlist of destinations for the forward proxy (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. When combined with --block, serves as exceptions to the blocklist"),
    ("block", Some("RULE"), "Blocklist of destinations for the forward proxy (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated. Combine with --allow to carve out exceptions"),
    ("mitm-ca-cert", Some("PATH"), "Path to PEM-encoded CA certificate (enables MITM together with --mitm-ca-key)"),
    ("mitm-ca-key", Some("PATH"), "Path to PEM-encoded CA private key"),
    ("mitm-ca-p12", Some("PATH"), "Path to PKCS#12 (.p12/.pfx) CA bundle (enables MITM)"),
    ("mitm-ca-passphrase", Some("STR"), "Passphrase for the PKCS#12 bundle or encrypted PEM key (prefer the env var or a passphrase file)"),
    ("mitm-ca-passphrase-file", Some("PATH"), "File containing the CA passphrase (trailing newline is trimmed)"),
    ("mitm-cert-ttl", Some("DURATION"), "In-memory TTL for generated MITM leaf certs, e.g. 30m, 1h, 3600s [default: 1h]"),
    ("mitm-cert-cache-max-entries", Some("N"), "Maximum cached MITM leaf certificates; expired then oldest entries are evicted, 0 = unlimited [default: 10240]"),
    ("mitm-insecure-host", Some("RULE"), "Accept invalid/self-signed upstream TLS certificates under MITM for matching destinations (IP, CIDR, FQDN, or *.domain); repeatable or comma-separated"),
    ("mitm-bypass-host", Some("RULE"), "Exclude matching destinations (IP, CIDR, FQDN, or *.domain) from MITM interception: they get an opaque CONNECT tunnel instead; repeatable or comma-separated"),
    ("mitm-insecure", None, "UNSAFE blind trust: skip upstream TLS certificate verification for ALL MITM targets"),
    ("socks-block-web", None, "Reject HTTP/HTTPS traffic over SOCKS4/4a/5 (works with or without MITM)"),
    ("error-page", Some("PATH"), "HTML template file for proxy-generated HTTP error pages (placeholders: {{status}}, {{reason}}, {{message}}, {{target}}) [default: built-in page]"),
    ("log-level", Some("LEVEL"), "Log level: QUIET, FATAL, ERROR, INFO, DEBUG, VERBOSE (case-insensitive) [default: INFO]"),
    ("log-format", Some("FMT"), "Access/SOCKS log format: text (logfmt) or json (NDJSON) [default: text]"),
    ("http-access-log", Some("PATH"), "Optional file path for HTTP/HTTPS access logs"),
    ("socks-log", Some("PATH"), "Optional file path for SOCKS4/4a/5 connection logs"),
];

mod plain {
    rusty_conduit_engine::shared_cli_flags!(env_prefix = "RUSTY_CONDUIT_");

    #[derive(Debug, clap::Parser)]
    pub struct Cli {
        #[command(flatten)]
        pub config: SharedConfigFlag,
        #[command(flatten)]
        pub listen: SharedListenFlags,
        #[command(flatten)]
        pub connection: SharedConnectionFlags,
        #[command(flatten)]
        pub mitm_log: SharedMitmLogFlags,
    }
}

mod ssh {
    rusty_conduit_engine::shared_cli_flags!(
        env_prefix = "RUSTY_CONDUIT_SSH_",
        reverse_proxy = true
    );

    #[derive(Debug, clap::Parser)]
    pub struct Cli {
        #[command(flatten)]
        pub config: SharedConfigFlag,
        #[command(flatten)]
        pub listen: SharedListenFlags,
        #[command(flatten)]
        pub connection: SharedConnectionFlags,
        #[command(flatten)]
        pub mitm_log: SharedMitmLogFlags,
    }
}

fn check(cmd: Command, prefix: &str, table: &[(&str, Option<&str>, &str)]) {
    let longs: Vec<&str> = cmd.get_arguments().filter_map(|a| a.get_long()).collect();
    let expected: Vec<&str> = table.iter().map(|(long, _, _)| *long).collect();
    assert_eq!(longs, expected, "flags and their order");
    for (long, value_name, help) in table {
        let arg = cmd
            .get_arguments()
            .find(|a| a.get_long() == Some(*long))
            .unwrap_or_else(|| panic!("missing --{long}"));
        assert!(!arg.is_hide_set(), "--{long} must be visible");
        let names: Vec<String> = arg
            .get_value_names()
            .unwrap_or_default()
            .iter()
            .map(|n| n.to_string())
            .collect();
        if let Some(v) = value_name {
            assert_eq!(names, vec![v.to_string()], "--{long} value name");
        }
        let env = arg.get_env().map(|e| e.to_string_lossy().into_owned());
        let expected_env = format!("{prefix}{}", long.to_uppercase().replace('-', "_"));
        assert_eq!(
            env.as_deref(),
            Some(expected_env.as_str()),
            "--{long} env var"
        );
        assert_eq!(
            arg.get_help().map(|h| h.to_string()).as_deref(),
            Some(*help),
            "--{long} help"
        );
        assert!(
            arg.get_long_help().is_none(),
            "--{long} has no separate long help"
        );
    }
    assert!(cmd
        .get_arguments()
        .any(|a| a.get_long() == Some("config") && a.is_global_set()));
}

#[test]
fn plain_variant_matches_the_family_contract() {
    check(plain::Cli::command(), "RUSTY_CONDUIT_", SHARED_FLAGS);
}

#[test]
fn switch_prefix_matches_the_family_contract() {
    mod switch {
        rusty_conduit_engine::shared_cli_flags!(env_prefix = "RUSTY_CONDUIT_SWITCH_",);

        #[derive(Debug, clap::Parser)]
        pub struct Cli {
            #[command(flatten)]
            pub config: SharedConfigFlag,
            #[command(flatten)]
            pub listen: SharedListenFlags,
            #[command(flatten)]
            pub connection: SharedConnectionFlags,
            #[command(flatten)]
            pub mitm_log: SharedMitmLogFlags,
        }
    }
    check(
        switch::Cli::command(),
        "RUSTY_CONDUIT_SWITCH_",
        SHARED_FLAGS,
    );
}

#[test]
fn ssh_variant_matches_the_family_contract() {
    check(ssh::Cli::command(), "RUSTY_CONDUIT_SSH_", SSH_SHARED_FLAGS);
}

#[test]
fn values_parse_from_flags_and_debug_redacts_the_passphrase() {
    use clap::Parser;
    let cli = plain::Cli::try_parse_from([
        "x",
        "--bind",
        "0.0.0.0",
        "--tcp-keepalive",
        "90s",
        "--allow",
        "a.example,10.0.0.0/8",
        "--mitm-ca-passphrase",
        "s3cret",
        "--mitm-insecure",
        "--log-level",
        "debug",
    ])
    .unwrap();
    assert_eq!(cli.listen.bind, Some("0.0.0.0".parse().unwrap()));
    assert_eq!(
        cli.connection.tcp_keepalive,
        Some(std::time::Duration::from_secs(90))
    );
    assert_eq!(cli.connection.allow.len(), 2);
    assert!(cli.mitm_log.mitm_insecure);
    let debug = format!("{cli:?}");
    assert!(!debug.contains("s3cret"), "{debug}");
    assert!(debug.contains("<redacted>"), "{debug}");
}
