# Host overrides (design)

Status: **proposed, not implemented.** Tracked in `docs/TODO.md`.

A host override maps a requested name to a different dial target, so dev and test
traffic for a made-up name reaches a real backend through any proxy in the family:

```text
app.test.net=http://192.168.0.123:8888
```

A client using the proxy requests `https://app.test.net/`. The proxy routes the
request as `app.test.net`, then dials `192.168.0.123:8888` instead. Through
`rusty-conduit-ssh` that dial goes out over `ssh -D`, so the backend can sit on the
SSH server's network. With MITM on and its CA trusted by the client, the browser gets
a valid certificate for `app.test.net` even when the backend speaks plain HTTP.

It works like an `/etc/hosts` entry plus a port forward that lives inside the proxy.
It is **not** a reverse proxy: there is one target per name, with no path-based
upstreams, no load balancing, and no header rewriting.

## Goals

- One name (or wildcard) maps to one `host[:port]` target, with an optional scheme
  saying what the backend speaks.
- Implemented once in the engine and inherited by `rusty-conduit`,
  `rusty-conduit-ssh`, `rusty-conduit-switch`, and `rusty-conduit-gui`.
- No client DNS setup: the client must hand the hostname to the proxy (any HTTP
  proxy client does; SOCKS5 clients need remote DNS, for example `socks5h://`).
- Reloadable in `rusty-conduit-switch` like the rest of the routing config.

## Non-goals

- Path- or header-based upstream selection, load balancing, health checks.
- Rewriting the `Host` header, the URL, cookies, redirects, or response bodies.
- **A plain HTTP client to an `https://` target** (TLS origination on the plain
  forward path). Decided: not supported. See the behavior table.
- Overrides on the `rusty-conduit-ssh` reverse (`ssh -R`) side. Overrides apply to
  the forward proxy only.

## Syntax

```text
PATTERN=TARGET
```

**Pattern** (case-insensitive, a trailing dot is ignored):

| Pattern | Matches |
|---|---|
| `app.test.net` | that name, any port |
| `app.test.net:443` | that name, port 443 only |
| `*.test.net` | any subdomain of `test.net` (not `test.net` itself), any port |
| `*.test.net:80` | any subdomain, port 80 only |
| `10.0.0.5`, `10.0.0.5:80`, `[fd00::5]:80` | an IP literal the client asked for |

Wildcards use the same `*.` semantics as the destination filter (`src/filter.rs`).

**Precedence** is by specificity, never by order: exact name with port, then exact
name, then wildcard with port, then wildcard. Among wildcards, the longest suffix
wins. Two entries with the same pattern are a validation error.

**Target:**

| Target | Upstream leg | Port when omitted |
|---|---|---|
| `192.168.0.123:8888` (bare) | opaque: whatever the client speaks | the client's port |
| `http://192.168.0.123:8888` | plain HTTP | 80 |
| `https://192.168.0.123:8888` | TLS, certificate **not verified** | 443 |

The target host may be an IP literal or a hostname. A hostname is resolved by
whatever performs the dial: the local resolver for `direct`, the far end for
`socks5` / `socks4a` / `ssh -D` / `CONNECT` upstreams. Targets take no path, query,
user info, or other schemes; validation rejects them.

## Behavior

The override is applied **after routing and immediately before the dial**. Routing,
rules, `test-route`, and access logs keep seeing the requested name, so a
`rusty-conduit-switch` rule can choose the profile for `app.test.net` and the
override then chooses the address that profile dials.

The `Host` header, the request URL, and the TLS server name stay the requested name
(`app.test.net`), which suits backends that serve several sites by name.

| Client request | Target scheme | Result |
|---|---|---|
| `http://app.test.net` (plain forward) | bare or `http://` | request forwarded to the target |
| `http://app.test.net` (plain forward) | `https://` | **not supported**: `502` with a proxy error page (note 1) |
| `https://app.test.net`, MITM on | `https://` | MITM; upstream TLS to the target, SNI `app.test.net`, certificate not verified |
| `https://app.test.net`, MITM on | `http://` | MITM; upstream plain HTTP/1.1 to the target (new code path) |
| `https://app.test.net`, MITM on | bare | MITM as today; upstream TLS to the target, verified normally against `app.test.net` |
| `https://app.test.net`, MITM off or bypassed | any | opaque `CONNECT` tunnel to the target; scheme ignored |
| SOCKS4/4a/5 client | any | raw TCP to the target; scheme ignored |

Notes:

1. **Plain HTTP client, `https://` target.** The proxy answers `502 Bad Gateway`
   with a proxy error page whose message names the override
   (`host override for app.test.net requires HTTPS`). It does not fall back to
   plain HTTP, and it does not originate TLS. The same override still works for
   `https://app.test.net` clients, so it is not a validation error.
2. **MITM off or bypassed.** When an override has an `http://` or `https://` target
   but MITM is off, or the name matches `--mitm-bypass-host` / `[mitm].bypass_hosts`,
   startup and `validate` log a warning: the scheme cannot take effect for HTTPS
   clients. A rule's `bypass_mitm` is only known per request, so it gets a
   `DEBUG` line when it disables a scheme.
3. **Upstream proxy profiles and plain HTTP.** Today plain HTTP through an `http` /
   `https` upstream proxy profile sends the absolute URL to that proxy
   (`src/http/forward.rs`, `forward_proxies`), which would resolve the requested
   name itself and lose the override. For an overridden request, the engine instead
   opens a `CONNECT` tunnel through that profile to the target and sends the
   request in origin form with the original `Host` header. Requests without an
   override keep the absolute-form behavior.
4. **SOCKS4.** A SOCKS4 client sends only an IP, so only IP-literal patterns can
   match it. SOCKS4a and SOCKS5 with a domain name match name patterns.
5. **Failover.** The rewritten target is dialed through every entry of the failover
   chain, in order, exactly as the original target would be.

### Certificate verification for `https://` targets

An `https://` target skips upstream certificate verification for that connection
only. Handshake signatures are still checked, as in the existing insecure modes.

- The MITM interceptor keeps a second upstream `ClientConfig` with the no-verify
  verifier and chooses it per connection when the dial used an `https://` override.
  The insecure decision is not added to `insecure_hosts`: those are fixed at
  startup (pinned across `rusty-conduit-switch` reloads), and a target IP would
  never match anyway, because verification uses the requested name.
- Startup and `validate` log one warning per `https://` override, matching the
  existing `--mitm-insecure-host` warnings.
- A bare target keeps normal verification, so `--mitm-insecure-host` remains the
  way to skip verification for a bare override.

### Destination filter

The filter is checked on the requested name (as today, by the router) **and** on the
override target before dialing. For an IP literal target that is a plain IP check;
for a hostname target the name is checked, and `direct` dials also check every
resolved IP as they do today. Denied overrides return `403` and log like other filter
denials. This keeps a block list effective when an override points at it.

### `resolve_dns` conditions

Routing still sees the requested name, which usually has no public DNS record. When
the override target is an IP literal, `resolve_dns` conditions use that IP for the
requested name instead of a DNS lookup, as an `/etc/hosts` entry would. A hostname
target is not resolved for routing.

### Logging

- `DEBUG`: `host override app.test.net:443 -> https://192.168.0.123:8888` per dial.
- Access records keep `target` as the requested name. No new access-record field in
  the first version, so log parsers are unaffected.
- Startup summary lists the number of overrides; `INFO` lists each one at startup and
  after each reload.

## Engine changes

- **Model** (`src/routing.rs`): a serde type for the override list
  (`Serialize` omits it when empty), validated by `RoutingInput::compile()`. Invalid
  patterns, targets, schemes, ports, and duplicates are configuration errors.
- **Compiled table** in `RoutingState`: exact `name[:port]` keys hashed, wildcard
  suffixes checked longest-first, IP literals by value. Hot reload swaps it with the
  rest of `RoutingState` through `SharedRouting`.
- **Dial sites** (all four get the same helper): `src/http/forward.rs`,
  `src/http/tunnel.rs`, `src/http/mitm_tunnel.rs`, and `src/socks/mod.rs`
  (`route_and_dial`).
- **MITM** (`src/http/mitm_tunnel.rs`): per-connection choice of the plain-HTTP
  upstream path or the no-verify `ClientConfig`; the plain path speaks HTTP/1.1 only.
- **Forward path** (`src/http/forward.rs`): the `CONNECT`-through-upstream-proxy case
  in note 3, and the `502` for note 1.
- **`cli-support`**: add `--host-override PATTERN=TARGET` (repeatable) to
  `shared_cli_flags!`, and a shared `[host_overrides]` TOML section type, so all
  three CLIs expose identical names. Env var per CLI, comma-separated, following the
  existing `RUSTY_CONDUIT_*` naming.
- **`test-support`**: no new fixtures expected; the HTTP origin and TLS origin cover
  both target schemes.
- **Docs**: divergence-ledger entry (decision `option`: opt-in, no change without
  configuration); Feature Map entry in `DOX.md`.
- **Release**: minor version (new API, no breaking change), then the workspace
  release order.

### Tests

- Matching precedence, wildcard, port, IP-literal, and case/trailing-dot handling.
- Each row of the behavior table, through `direct` and through a SOCKS5 upstream.
- Plain HTTP via an `http` upstream profile uses `CONNECT` and keeps `Host`.
- Filter denies an override target; `resolve_dns` uses the override IP.
- Hot reload adds, changes, and removes overrides without restarting.
- `--no-default-features` build and tests still pass.

## Consumer changes

| Repo | Work |
|---|---|
| `rusty-conduit` | flag, env var, TOML section, startup warnings, docs |
| `rusty-conduit-ssh` | same, forward side only; docs show reaching a host on the SSH server's network |
| `rusty-conduit-switch` | same, plus reload and `test-route` output (`override=https://192.168.0.123:8888`) |
| `rusty-conduit-gui` | override table editor on Proxies and on SSH Tunnel Forward listeners, saved in the app data, CLI `config.toml` import/export, External TOML mode |
| workspace | after release: `README.md`, `site/index.html`, `docs/` use-case recipe, and an `examples/` project if one fits |

## Example

```toml
[host_overrides]
"app.test" = "http://192.168.0.123:8888"
"api.test:443" = "https://192.168.0.124:8443"
"*.staging.test" = "10.0.0.20"
```

```sh
curl --proxy http://127.0.0.1:8080 --cacert mitm-ca.pem https://app.test/
```

Docs and examples use the reserved `.test` TLD, which can never resolve publicly.
`test.net` is a real registered domain.
