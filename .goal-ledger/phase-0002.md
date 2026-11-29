# phase-0002 — Breaking API: F-07 PinnedRouting, with_mitm flag, F-05 non_exhaustive

- Status: done
- Owner: executor
- Depends on: phase-0001
- Goal: `RouteResolver::pin` returns a `PinnedRouting` value, so pinning a hot-reloadable resolver allocates nothing; `EngineHandlers::with_mitm` loses its unused `socks_block_web` parameter; the caller-filled option structs are `#[non_exhaustive]`.
- Done when: `RouteResolver::pin` returns `PinnedRouting`, the private `PinnedState` is gone, `EngineHandlers::with_mitm` takes only the interceptor, the nine structs in sub-task 6 carry `#[non_exhaustive]`, and `## Verify` exits 0.
- Pattern to follow: `src/routing.rs:1074` (`impl RouteResolver for PinnedState`): the `PinnedRouting::State` arms copy its method bodies.

## Context
All three are breaking API changes, which is why they ship in `v0.8.0` (F-05 by user decision at Gate A, 2026-11-29). `#[non_exhaustive]` only affects other crates: code inside `src/` keeps its struct literals, but `tests/*.rs` and `examples/*.rs` are separate crates and must switch to `let mut x = T::default(); x.field = value;` (for `AccessLogConfig`, which has no `Default`: `AccessLogConfig::new(..)` then field assignment). The serde config types (`RuleConfig`, `RoutingConfig`, `RoutingTableConfig`, `ProfileConfig`), `KeepaliveSettings`, and the output types `MitmSettings` / `LoggingSettings` are deliberately not marked. No consumer implements `RouteResolver` or calls `pin()` (checked workspace-wide on 2026-11-29); consumers do call `with_mitm(.., false)`, and they are ported in phase-0006 and the later consumer goals. Decided design (do not vary it):

```rust
/// A routing view fixed when it was pinned ([`RouteResolver::pin`]): its `resolve` and
/// `state` stay consistent with each other.
#[derive(Clone, Debug)]
pub enum PinnedRouting {
    /// One snapshot of a built-in resolver; pinning only clones the `Arc`.
    State(Arc<RoutingState>),
    /// A custom resolver's own pinned view.
    Custom(Arc<dyn RouteResolver>),
}
```

`PinnedRouting` implements `RouteResolver`: `resolve` → `State(s) => s.router.route(req)`, `Custom(r) => r.resolve(req)`; `state` → `Arc::clone(s)` / `r.state()`; `pin` → `self.clone()`; `resolve_with_ips` → `Some(s.router.route_with_ips(req, ips))` / `r.resolve_with_ips(req, ips)`.

## Scope
- In: `src/routing.rs`, `src/http/mod.rs`, `src/http/mitm_tunnel.rs`, `src/socks/mod.rs`, `src/server.rs`, `src/upstream/mod.rs`, `src/upstream/http.rs`, `src/mitm/mod.rs`, `src/logging.rs`, `src/import/airswitch.rs`, `src/cli_support/file.rs` (attribute lines only in the last six, except `src/server.rs` sub-task 5), `tests/*.rs`, `examples/route_bench.rs`, plus any other file under `src/`, `tests/` or `examples/` that calls `.with_mitm(` with two arguments on `EngineHandlers`
- Out: `src/http/mod.rs`'s own `HttpProxy::with_mitm` (one argument, unchanged), every DOX.md and `docs/` file (phase-0007), `Cargo.toml`

## Sub-tasks
1. [done] In `src/routing.rs`, add `PinnedRouting` and its `impl RouteResolver` exactly as in `## Context`, directly above `impl RouteResolver for RoutingState`. Change the trait method to `fn pin(&self) -> PinnedRouting;` and update its doc comment's last sentence to "(for a hot-reloadable resolver: the current snapshot, without allocating)". Change `RoutingState::pin` to `PinnedRouting::State(Arc::new(self.clone()))`, `ArcSwap<RoutingState>::pin` to `PinnedRouting::State(self.load_full())`, keep `SharedRouting::pin` delegating, and delete `struct PinnedState` with its impl. Update the test `Custom` resolver near `src/routing.rs:1629` to return `PinnedRouting::Custom(Arc::new(Custom(Arc::clone(&self.0))))`. — done when: `cargo check --locked --lib` reports errors only in `src/http/` or `src/socks/` (or none).
2. [done] Fix the engine call sites: `src/http/mod.rs` (`serve`, around line 225, and the `RequestCtx` field that stores `route`), `src/socks/mod.rs` (`route_and_dial`, around line 297: `route.as_ref()` becomes `&route`), `src/http/mitm_tunnel.rs` (`decide`, around line 1018, and the `Dialer` field that stores `route`). Allowed edits: change a field or binding type from `Arc<dyn RouteResolver>` to `PinnedRouting` where it holds a pinned value, replace `x.as_ref()` with `&x` where a `&dyn RouteResolver` is needed, and add the `PinnedRouting` import. Find every remaining error with `cargo check --all-targets --all-features --locked`. — done when: that command exits 0 except for errors in `tests/route_resolver.rs`.
3. [done] In `tests/route_resolver.rs`, change `MockResolver::pin` (line 47) to `fn pin(&self) -> PinnedRouting { PinnedRouting::Custom(Arc::new(self.clone())) }` and fix its imports; replace `pinned.as_ref()` with `&pinned` near `src/routing.rs:1609`. — done when: `cargo test --all-features --locked --test route_resolver` exits 0.
4. [done] Add `#[test] fn hot_reloadable_pin_is_a_snapshot_without_allocation()` to the `mod tests` of `src/routing.rs`: build a `SharedRouting` from a `RoutingState` (copy the setup at `src/routing.rs:1604`), assert `matches!(shared.pin(), PinnedRouting::State(ref s) if Arc::ptr_eq(s, &shared.load_full()))`, then `shared.store(..)` a state with a different `config_generation` and assert a pin taken before the store still reports the old `config_generation` while a new pin reports the new one. — done when: `cargo test --locked routing::tests::hot_reloadable_pin_is_a_snapshot_without_allocation` exits 0.
5. [done] In `src/server.rs:200`, change to `pub fn with_mitm(mut self, interceptor: Arc<MitmInterceptor>) -> Self { self.http = self.http.with_mitm(interceptor); self }` and remove the `socks_block_web` sentence from its doc comment (callers use `with_socks_block_web()`). Find two-argument callers with `grep -rn "with_mitm(" src tests examples` and drop their second argument; where it was `true`, append `.with_socks_block_web()`. — done when: `grep -rnE "with_mitm\([^)]*\), (true|false)\)" src tests examples` prints nothing and `cargo check --all-targets --all-features --locked` exits 0.
6. [done] Add `#[non_exhaustive]` on its own line directly above `pub struct` (below the derive and doc comment) for: `DialerOptions` (`src/upstream/mod.rs:380`), `RoutingInput` (`src/routing.rs:466`), `MitmOptions` (`src/mitm/mod.rs:61`), `ServerOptions` (`src/server.rs:276`), `AccessLogConfig` (`src/logging.rs:680`), `TlsOptions` (`src/upstream/http.rs:30`), `ImportOptions` (`src/import/airswitch.rs:85`), `MitmCliValues` (`src/cli_support/file.rs:106`), `LoggingCliValues` (`src/cli_support/file.rs:214`). Line numbers are from `bc69859` and may have shifted by a few lines. — done when: `grep -B1 -nE "^pub struct (DialerOptions|RoutingInput|MitmOptions|ServerOptions|AccessLogConfig|TlsOptions|ImportOptions|MitmCliValues|LoggingCliValues)\b" -r src | grep -c "non_exhaustive"` prints 9.
7. [done] Fix the resulting errors in `tests/*.rs` and `examples/route_bench.rs` (known: `tests/traffic_counters.rs`, `tests/mitm_counters.rs`, `tests/error_pages.rs`, `examples/route_bench.rs`) by rewriting each struct literal of a marked struct as `let mut x = T::default();` (or `AccessLogConfig::new(..)`) followed by one assignment per field the literal set, in the same order. Do not change any value. Find them with `cargo check --all-targets --all-features --locked`. — done when: that command exits 0.

## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --no-default-features --locked -- -D warnings
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo test --all-features --locked
cargo test --no-default-features --locked
! grep -rn "PinnedState" src tests
test "$(grep -B1 -nE '^pub struct (DialerOptions|RoutingInput|MitmOptions|ServerOptions|AccessLogConfig|TlsOptions|ImportOptions|MitmCliValues|LoggingCliValues)\b' -r src | grep -c non_exhaustive)" -eq 9
```

## Escalate when
- A call site needs more than the allowed edits in sub-task 2 (for example a lifetime error, or code that relies on `Arc<dyn RouteResolver>` being `'static` in a spawned task and does not accept `PinnedRouting`) → stop, set Status: needs-human — reason: the file:line and full compiler error.
- Any existing test changes its result → stop, set Status: needs-human — reason: test name and output.
- A two-argument `with_mitm` caller exists outside `src/`, `tests/`, `examples/` of this repository → leave it; note it in `## Log` (consumers are ported later).
- planner review 2026-11-29: accepted. Diff 176c0b5..8e8aff7 read (PinnedRouting exactly as designed; call sites only type/`&` changes; 9 non_exhaustive attributes; tests/examples rewritten default-then-assign with unchanged values). Verify re-run by planner: fmt, clippy x3 clean; tests 237 / 278 / 222 passed; no PinnedState; 9 non_exhaustive. Known issue: the executor's close commit 8e8aff7 has no Goal-ID / Goal-Phase trailers (validator error); history is not rewritten without user approval, recorded in GOAL.md Log.

## Log
- sub-task 1 done: `PinnedRouting` (State/Custom) + `impl RouteResolver` above `impl RouteResolver for RoutingState`; trait `pin` returns `PinnedRouting`; `RoutingState`/`ArcSwap`/`SharedRouting` pins return `PinnedRouting::State`; `struct PinnedState` deleted; test `Custom` resolver returns `PinnedRouting::Custom`; `cargo check --lib` errors only in src/http and src/socks
- sub-task 2 done: engine call sites moved to `PinnedRouting` — `RequestCtx.route` (http/mod.rs), `Dialer.route` + `Decided.route` (http/mitm_tunnel.rs); `route.as_ref()` -> `&route` in http/forward.rs, http/tunnel.rs, http/mod.rs, http/mitm_tunnel.rs, socks/mod.rs; `cargo check --all-targets --all-features` clean except tests/route_resolver.rs
- sub-task 3 done: `MockResolver::pin` returns `PinnedRouting::Custom`; `pinned.as_ref()` -> `&pinned` in src/routing.rs lib test; `cargo test --all-features --test route_resolver` exit 0 (2 passed)
- sub-task 4 done: added `routing::tests::hot_reloadable_pin_is_a_snapshot_without_allocation` (ptr_eq on pinned State, old vs new config_generation after store); test exits 0
- sub-task 5 done: `EngineHandlers::with_mitm` now takes only `interceptor`; dropped `, false` from 4 test callers (mitm_counters x3, error_pages, mitm_h2_upstream_reconnect); `with_socks_block_web` no longer branchable; grep for 2-arg callers empty; `cargo check --all-targets --all-features` exit 0
- sub-task 6 done: `#[non_exhaustive]` added below derive for all 9 structs (DialerOptions, RoutingInput, MitmOptions, ServerOptions, AccessLogConfig, TlsOptions, ImportOptions, MitmCliValues, LoggingCliValues); grep count = 9
- sub-task 7 done: rewrote 5 struct expressions (RoutingInput x4 in route_bench/error_pages/traffic_counters/mitm_counters; MitmOptions x1 in mitm_counters) as `T::default()` + field assignments; `cargo check --all-targets --all-features` exit 0
- Verify: fmt --check, clippy x3 (default/all-features/no-default-features), test x3 (default=exit0, all-features=288 passed, no-default-features=222 passed), `! grep PinnedState`, non_exhaustive count 9 — all pass

## Evidence
- cargo check --locked --lib → errors E0308/E0599 only at src/http/mod.rs:228, src/socks/mod.rs:303, src/http/mitm_tunnel.rs:1021 (expected: engine call sites)
- cargo check --all-targets --all-features --locked (after sub-2/3) → errors at src/routing.rs:1624 `pinned.as_ref` and tests/route_resolver.rs:47 (expected: test-only)
- cargo test --all-features --locked --test route_resolver → ok. 2 passed
- cargo test --locked routing::tests::hot_reloadable_pin_is_a_snapshot_without_allocation → ok. 1 passed
- cargo check --all-targets --all-features --locked (after sub-7) → Finished, no warnings
- cargo fmt --check → exit 0 (after `cargo fmt` rewrap)
- cargo clippy --all-targets --locked / --no-default-features / --all-features -- -D warnings → exit 0 all three
- cargo test --locked → exit 0; --all-features → 288 passed; --no-default-features → 222 passed
- grep -rn "PinnedState" src tests → no matches
- grep -B1 -nE '^pub struct (DialerOptions|RoutingInput|MitmOptions|ServerOptions|AccessLogConfig|TlsOptions|ImportOptions|MitmCliValues|LoggingCliValues)\b' -r src | grep -c non_exhaustive → 9
