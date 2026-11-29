# phase-0007 — Divergence ledger, docs, and version 0.8.0

- Status: done
- Owner: executor
- Depends on: phase-0006
- Goal: every change in this goal is recorded in the engine's docs, and the crate version is `0.8.0`, ready for the planner to tag after acceptance.
- Done when: `Cargo.toml` and `Cargo.lock` say `0.8.0` for `rusty-conduit-engine`; `docs/DIVERGENCE-LEDGER.md` has the entries given in `## Context`; `docs/TODO.md` no longer lists the routing follow-ups or the `with_mitm` cleanup; `DOX.md` Feature Map lists the new `reverse` module and the updated entries; `/tmp/rce-v080-release-notes.md` exists; `## Verify` exits 0.
- Pattern to follow: `docs/DIVERGENCE-LEDGER.md:96` (`M-19`): the row format for each new entry.

## Context
The planner wrote the exact text below after phases 0001–0006 were done (the F-03 and F-08 wording depends on their approved designs). The executor copies it verbatim; it does not write its own wording. No tag is created here: tagging is a planner Git operation after Gate D and user acceptance.

Each block below is fenced; copy the text between the fences exactly.

**A. `docs/DIVERGENCE-LEDGER.md`** — append these six rows at the end of the file, directly after the `| M-22 |` row (same table):

```text
| M-23 | `net`, `upstream` | all, GUI | Performance only; no decision or message changes (F-06). `direct` dials answer the destination filter's domain rules from the hashed `CompiledFilter` index (`DirectDialer::with_filter` compiles the `HostFilter` once); IP/CIDR rules are still scanned. `connect_upstream_filtered` keeps its public signature and scanning behavior, and the proxy dialers still use it. | keep | `src/net.rs` (`DialFilter`, `connect_upstream_compiled`, `dial_filter_compiled_agrees_with_scan`), `src/filter.rs` (`CompiledFilter::domain_allowed` / `domain_blocked`), `src/upstream/direct.rs` |
| M-24 | `routing`, `server` | embedders, all, GUI | Breaking API (F-07): `RouteResolver::pin` returns the new `PinnedRouting` enum (`State(Arc<RoutingState>)` for the built-in resolvers, `Custom(Arc<dyn RouteResolver>)` for custom ones) instead of `Arc<dyn RouteResolver>`, so pinning a hot-reloadable resolver (`ArcSwap<RoutingState>`, `SharedRouting`) clones an `Arc` instead of allocating. `EngineHandlers::with_mitm` drops its unused `socks_block_web` parameter; a caller that passed `true` calls `with_socks_block_web()`. No behavior change. | keep | `src/routing.rs` (`PinnedRouting`, `hot_reloadable_pin_is_a_snapshot_without_allocation`), `src/server.rs` (`EngineHandlers::with_mitm`), `tests/route_resolver.rs` |
| M-25 | option structs | all, GUI | Breaking API (F-05): `DialerOptions`, `RoutingInput`, `MitmOptions`, `ServerOptions`, `AccessLogConfig`, `TlsOptions`, `ImportOptions`, `MitmCliValues`, `LoggingCliValues`, and the new `ReverseProxyOptions` are `#[non_exhaustive]`. Other crates build them from `Default` (or `AccessLogConfig::new`) and assign fields, so adding a field is no longer a breaking change. The serde config types, `KeepaliveSettings`, and the output types `MitmSettings` / `LoggingSettings` are unchanged. No behavior change. | keep | the ten struct definitions; `tests/*.rs`, `examples/route_bench.rs` |
| M-26 | `reverse` (new) | `-ssh`, GUI | The reverse proxy both consumers kept (`rusty-conduit-ssh` `src/reverse.rs`, the GUI's `conduit-runtime/src/reverse.rs`) moves to the engine (F-04): `ReverseProxyOptions` (remote bind, ports, connection cap, filter, MITM flag, keepalive; `listen_plan`, `routing`), `ReverseForward` (`spec()`), and `ReverseProxy::start(opts, mitm, logger, build_handlers)`, where the consumer's closure builds the engine handlers for the reverse routing. Ephemeral loopback listeners, `direct`-only routing with the filter on the direct dialer, the listening log line, the MITM cache reaper, and drain-on-shutdown match both copies. Differences: `start` returns `Ok(None)` when both ports are 0 (the GUI checks its own `reverse_enabled` flag first, as before); the GUI adapter builds the reverse MITM state before the reverse routing, so only the order of two startup error messages could differ. | keep | `src/reverse.rs` (5 tests) |
| M-27 | `router` | all, GUI | Routing performance only; no routing decision changes (F-08). The host-only run index (`HostRun`) is replaced by a table-wide `RuleIndex`: every rule is filed under one gate from `RuleMatcher::gate` (host keys, host regexes in one `RegexSet`, the literal host of `url_wildcard` patterns, IP-literal only, visible URL only, or always checked), and candidates are tried in rule order through the full matcher, so the evaluated rules are a subset of the linear scan's (no extra `resolve_dns` lookups). 5000 rules: `url_wildcard` 45 µs → 0.16 µs per route, mixed kinds 29.5 µs → 0.7 µs; host and wildcard rules unchanged (about 90–110 ns). API: the public `Condition::UrlWildcard` payload becomes `{ re, hosts }` (no consumer references it). | keep | `src/router/index.rs`, `src/router/condition.rs` (`Gate`, `url_wildcard_host`), `src/router/mod.rs` (`indexed_first_match_equals_linear_scan`, `indexed_first_match_resolves_dns_only_when_the_scan_would`), `examples/route_bench.rs` |
| M-28 | `cli_support::flags` (new) | all | The 26 family-wide command-line flags are declared once in `shared_cli_flags!` (F-03). It expands in the calling crate, against that crate's own `clap`, into `SharedConfigFlag`, `SharedListenFlags`, `SharedConnectionFlags`, and `SharedMitmLogFlags`, which each CLI flattens where those runs sit, so flag names, env vars (`<prefix><FLAG>`), help texts, and `--help` order are unchanged (`reverse_proxy = true` gives `rusty-conduit-ssh` its forward-proxy wording). Difference: `SharedMitmLogFlags`'s `Debug` redacts the CA passphrase, which the CLIs' derived `Debug` printed. `clap` is a dev-dependency only. | keep | `src/cli_support/flags.rs` (`shared_cli_flags!`, `parse_duration`), `tests/cli_flags.rs` |
```

**B. `docs/TODO.md`** — replace the whole bullet that starts `- **Breaking cleanup (next major / `v0.6.0` + CLI `v3.0.0`):**` (with its two sub-bullets) and the whole bullet that starts `- **Routing follow-ups from P-09.**` with exactly:

```text
- **Breaking cleanup (pair with the next major CLI release, `v3.0.0`):** optionally rename the
  `blocked_web_in_mitm` SOCKS access-log status (`web_guard::BLOCKED_STATUS`) to `blocked_web`,
  since SOCKS web blocking is now standalone; breaking for log parsers.
```

**C. `DOX.md`** — five exact replacements (each old text occurs once):

1. Old: `the Auto Switch `Router` (host-only rule runs indexed for first-match lookups; exact names, `*.d` / `**.d` suffixes, and combined regexes per condition)` → New: `the Auto Switch `Router` (a table-wide first-match index over host keys, host-regex sets, `url_wildcard` hosts, and IP-literal and visible-URL gates; exact names, `*.d` / `**.d` suffixes, and combined regexes per condition)`
2. Old: `The router checks it through `CompiledFilter` (domain rules hashed).` → New: `The router and `direct` dials check it through `CompiledFilter` (domain rules hashed).`
3. Old: `passes them through `RouteResolver::resolve_with_ips`. Start: `src/routing.rs`.` → New: `passes them through `RouteResolver::resolve_with_ips`; `pin` returns a `PinnedRouting` view (no allocation for the built-in resolvers). Start: `src/routing.rs`.`
4. Insert this new line directly after the line that starts `- **Upstream dialers and failover**`:
```text
- **Reverse proxy** — a second engine server on ephemeral loopback ports, published through a remote forward (for example `ssh -R`), that egresses only through `direct` with its filter on the direct dialer: `ReverseProxyOptions`, `ReverseForward`, `ReverseProxy` (the consumer's closure builds the engine handlers). Start: `src/reverse.rs`.
```
5. Old: `and the shared `[mitm]` / `[logging]` config-file sections with their command-line merge (`file`: `FileMitmConfig`, `FileLoggingConfig`, `merge_mitm`, `merge_logging`, `FileValueError`). Start: `src/cli_support/mod.rs`. Files: `src/cli_support/fdlimit.rs`, `src/cli_support/preflight.rs`, `src/cli_support/file.rs`.` → New: `the shared `[mitm]` / `[logging]` config-file sections with their command-line merge (`file`: `FileMitmConfig`, `FileLoggingConfig`, `merge_mitm`, `merge_logging`, `FileValueError`), and the family-wide command-line flags (`flags`: `shared_cli_flags!`, `parse_duration`). Start: `src/cli_support/mod.rs`. Files: `src/cli_support/fdlimit.rs`, `src/cli_support/preflight.rs`, `src/cli_support/file.rs`, `src/cli_support/flags.rs`, `tests/cli_flags.rs`.`
6. Old: `wait for shutdown signals (tokio `signal`), and define shared config-file section types (serde only, no file loading).` → New: `wait for shutdown signals (tokio `signal`), define shared config-file section types (serde only, no file loading), and declare the family-wide command-line flags (`shared_cli_flags!`, expanded in the consumer).`

**D. `src/router/DOX.md`** — two exact replacements:

1. Replace the whole bullet that starts `- The first-match index must give exactly the linear scan's answer:` with:
```text
- The first-match index (`index.rs`) must give exactly the linear scan's answer. Every rule is filed under one `Gate` (`RuleMatcher::gate`) that is a necessary condition of the rule; candidates are tried in ascending rule order through the full matcher, so no `resolve_dns` lookup happens that the scan would not make; hosts that are not lowercase ASCII and tables under `MIN_INDEXED_RULES` rules are scanned; the `url_wildcard` host key relies on case-sensitive URL wildcards (`url_wildcard_host`). `first_match_linear` and `HostWildcardMatcher`'s full regex are the test references; keep the equivalence tests passing.
```
2. Replace the whole bullet that starts `- **First-match index** —` with:
```text
- **First-match index** — `RuleIndex`: each rule's gate (host keys, one `RegexSet` for host regexes, `url_wildcard` hosts, IP-literal and visible-URL lists, the always-checked list), merged in rule order. Start: `index.rs`. Files: `mod.rs` (`Table::first_match`), `condition.rs` (`Gate`).
```

**E. `src/upstream/DOX.md`** — one exact replacement. Old: `- **`direct` dialer** — OS-resolver connect (Happy Eyeballs across multiple addresses) with `TCP_NODELAY` and keepalive.` → New: `- **`direct` dialer** — OS-resolver connect (Happy Eyeballs across multiple addresses) with `TCP_NODELAY`, keepalive, and the destination filter checked through `CompiledFilter`.`

**F. `/tmp/rce-v080-release-notes.md`** — write exactly:

```text
rusty-conduit-engine v0.8.0

Breaking release: consumers port to the new API. Divergence ledger entries M-23 to M-28.

- `direct` dials check the destination filter through the compiled index (M-23).
- `RouteResolver::pin` returns `PinnedRouting` (no allocation when pinning a hot-reloadable resolver); `EngineHandlers::with_mitm` drops its unused `socks_block_web` parameter (M-24).
- Caller-filled option structs are `#[non_exhaustive]`: build them from `Default` and assign fields (M-25).
- New `reverse` module (`ReverseProxyOptions`, `ReverseForward`, `ReverseProxy`), replacing the copies in rusty-conduit-ssh and the GUI (M-26).
- Table-wide first-match index: 5000 `url_wildcard` rules route in about 0.16 µs (was 45 µs), mixed rule lists in about 0.7 µs (was 29.5 µs); no routing decision changes (M-27).
- `cli-support`: `shared_cli_flags!` declares the family-wide CLI flags once; `clap` stays out of the engine's normal dependencies (M-28).
```

## Scope
- In: `Cargo.toml` (the `version` line only), `Cargo.lock`, `docs/DIVERGENCE-LEDGER.md`, `docs/TODO.md`, `DOX.md` (only the six replacements in `## Context` C), `src/router/DOX.md`, `src/upstream/DOX.md`, `/tmp/rce-v080-release-notes.md`
- Out: all source code; the DOX framework rules above `## Project Contract` in `DOX.md`

## Sub-tasks
1. [done] Set `version = "0.8.0"` in `Cargo.toml` and run `cargo check --locked --offline || cargo check --offline` so `Cargo.lock` records it. — done when: `grep -A1 'name = "rusty-conduit-engine"' Cargo.lock | grep -q '0.8.0'` exits 0.
2. [done] Add `## Context` A verbatim. — done when: `grep -c '^| M-2[3-8] ' docs/DIVERGENCE-LEDGER.md` prints 6.
3. [done] Apply `## Context` B, C, D and E verbatim. — done when: `grep -q 'src/reverse.rs' DOX.md && grep -q 'RuleIndex' src/router/DOX.md && grep -q CompiledFilter src/upstream/DOX.md && ! grep -q 'Routing follow-ups from P-09' docs/TODO.md` exits 0.
4. [done] Write `## Context` F to `/tmp/rce-v080-release-notes.md`. — done when: the file exists and starts with `rusty-conduit-engine v0.8.0`.

## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
grep -q '^version = "0.8.0"' Cargo.toml
test "$(grep -c '^| M-2[3-8] ' docs/DIVERGENCE-LEDGER.md)" -eq 6
test -s /tmp/rce-v080-release-notes.md
```

## Escalate when
- an old text quoted in `## Context` B–E is not found exactly once in its file → stop, set Status: needs-human — reason: which file and which old text.
- `cargo check` wants to change any dependency version other than the engine's own → stop, set Status: needs-human — reason: the lock diff.

## Log
- phase-0007 begun: set version = "0.8.0" in Cargo.toml; cargo check --locked failed (lock needed updating) then cargo check --offline rebuilt v0.8.0; Cargo.lock records 0.8.0
- phase-0007 sub-task 2: appended six ledger rows M-23..M-28 verbatim after the M-22 row in docs/DIVERGENCE-LEDGER.md
- phase-0007 sub-task 3: TODO.md (removed Routing follow-ups bullet; collapsed Breaking cleanup to one line); DOX.md (Feature Map Router/index/filter/route-resolver lines, CLI support line + Feature Map CLI line, new Reverse proxy line after Upstream dialers); src/router/DOX.md (first-match index + Local Contracts); src/upstream/DOX.md (direct dialer line)
- phase-0007 sub-task 4: wrote /tmp/rce-v080-release-notes.md verbatim from Context F
- VERIFY cargo fmt --check → exit 0
- VERIFY cargo clippy --all-targets --all-features --locked -- -D warnings → exit 0 (Finished, no warnings)
- VERIFY cargo test --all-features --locked → exit 0; 288 passed, 0 failed across all targets
- VERIFY grep -q '^version = "0.8.0"' Cargo.toml → VERSION_OK
- VERIFY M-count == 6 → M_COUNT_EQ6; test -s /tmp/rce-v080-release-notes.md → RELEASE_NOTES_OK
- phase-0007 validator pre-fix: ## Sub-tasks had duplicate todo 3/4 (numbered 1,2,3,4,3,4) → removed the duplicate todo 3/4 lines; re-run validator reports only the known 8e8aff7 trailer error (ignorable per phase file)
- planner review 2026-11-29: accepted. Diff 4d8c922..e0d8a1e read: every text copied verbatim from ## Context; Cargo.lock changes only the engine's own version; release notes at /tmp/rce-v080-release-notes.md

## Evidence
- cargo check --locked --offline (failed: cannot update lock under --locked) || cargo check --offline → Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.19s, Checking rusty-conduit-engine v0.8.0
- grep -A1 'name = "rusty-conduit-engine"' Cargo.lock | grep -q '0.8.0' → DONE_WHEN_PASS
- grep -c '^| M-2[3-8] ' docs/DIVERGENCE-LEDGER.md → 6
- grep -q 'src/reverse.rs' DOX.md && grep -q 'RuleIndex' src/router/DOX.md && grep -q CompiledFilter src/upstream/DOX.md && ! grep -q 'Routing follow-ups from P-09' docs/TODO.md → DONE_WHEN_PASS
- test -s /tmp/rce-v080-release-notes.md && head -1 | grep -q '^rusty-conduit-engine v0.8.0' → DONE_WHEN_PASS
- python3 scripts/validate_goal_ledger.py --root . (pre-fix) → 2 errors (duplicate sub-tasks + known 8e8aff7 trailer); after removing duplicate todo 3/4 → 1 error (known 8e8aff7 trailer only, ignorable)
