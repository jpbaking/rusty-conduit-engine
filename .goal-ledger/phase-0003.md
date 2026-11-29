# phase-0003 — F-04: engine ReverseProxy

- Status: done
- Owner: executor
- Depends on: phase-0002
- Goal: a public `rusty_conduit_engine::reverse` module that both consumer copies (`rusty-conduit-ssh/src/reverse.rs`, `rusty-conduit-gui/crates/conduit-runtime/src/reverse.rs`) can be replaced with.
- Done when: `src/reverse.rs` exists with the API in `## Context`, `src/lib.rs` declares `pub mod reverse;`, its four tests pass, and `## Verify` exits 0.
- Pattern to follow: `/Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-gui/crates/conduit-runtime/src/reverse.rs` (read only; never edit it): the `start` body, `ReverseForward::spec`, and the tests `spec_brackets_ipv6_and_maps_to_remote_forward`, `reverse_plan_uses_ephemeral_loopback`, `reverse_filter_checks_resolved_ips_for_hostnames`, `start_binds_loopback_listeners_and_reports_forwards` are the code to adapt.

## Context
Both consumer copies share one core: an ephemeral-loopback `ListenPlan`, routing that egresses only through `direct` with the reverse filter on the dialer (`DialerOptions::filter`, never `RoutingInput::filter`), bind, one `ReverseForward` per listener, a MITM cache reaper, and drain-on-shutdown. They differ only in how they build engine handlers and MITM state, so the engine takes a closure that builds the handlers from the reverse `SharedRouting`. Decided API (names and types are fixed):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReverseForward { pub remote: SocketAddr, pub local: SocketAddr }
impl ReverseForward { pub fn spec(&self) -> String /* format!("{}:{}", self.remote, self.local) */ }

#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ReverseProxyOptions {
    pub remote_bind: IpAddr,            // default 127.0.0.1
    pub http_port: u16,                 // remote port; 0 = off (default 0)
    pub socks_port: u16,                // remote port; 0 = off (default 0)
    pub max_connections: usize,         // default crate::server::DEFAULT_MAX_CONNECTIONS
    pub filter: Option<HostFilter>,     // default None
    pub mitm_enabled: bool,             // default false
    pub keepalive: Option<KeepaliveSettings>, // default Some(KeepaliveSettings::DEFAULT)
}
impl Default for ReverseProxyOptions { /* the defaults above */ }
impl ReverseProxyOptions {
    pub fn enabled(&self) -> bool          // http_port != 0 || socks_port != 0
    pub fn is_multiplexed(&self) -> bool   // http_port > 0 && http_port == socks_port
    pub fn listen_plan(&self) -> ListenPlan                       // body of the GUI's reverse_listen_plan
    pub fn routing(&self) -> Result<RoutingState, RoutingSetupError> // body of the GUI's reverse_routing
}

#[derive(Debug)]
pub struct ReverseProxy { forwards: Vec<ReverseForward>, token: CancellationToken,
                          run: JoinHandle<ShutdownReport>, reaper: Option<JoinHandle<()>> }
impl ReverseProxy {
    pub async fn start<F>(opts: &ReverseProxyOptions, mitm: Option<&MitmState>, logger: &Logger,
                          build_handlers: F) -> Result<Option<Self>, String>
    where F: FnOnce(SharedRouting) -> Arc<dyn ProtocolHandlers>;
    pub fn forwards(&self) -> &[ReverseForward];
    pub fn local_listeners(&self) -> Vec<SocketAddr>;
    pub async fn shutdown(self) -> ShutdownReport;
}
```

`start` returns `Ok(None)` when `!opts.enabled()`. Otherwise: `opts.routing()` (error text `reverse proxy routing setup failed: {e}`) → `.shared()` → `build_handlers(routing)` → `Server::bind(opts.listen_plan(), handlers, logger.clone())` (error text `reverse proxy: {e}`) `.with_max_connections(opts.max_connections).with_tcp_keepalive(opts.keepalive)`; the forwards loop and its `logger.info` line are the GUI's (the line uses `forward.spec()`; it is byte-identical to the ssh copy's); the reaper is `mitm.map(|m| m.cache.spawn_reaper(token.clone(), logger.clone()))`. The `start` doc comment says: the closure builds the engines for the reverse routing and should give its access logger `ProxyDirection::Reverse`; MITM must use its own state and certificate cache, never the forward path's tunnel profile. The module doc comment is the GUI file's lines 1–12 with "`ssh -R` (or `tcpip-forward`)" reworded to "a remote forward (for example `ssh -R`)" and the "vault" phrase removed. `to_remote_forward` stays in the GUI (it builds a `conduit_ssh` type).

## Scope
- In: `src/reverse.rs` (new), `src/lib.rs`
- Out: every file in other repositories (read only), `src/server.rs`, `src/routing.rs`, all docs (phase-0007)

## Sub-tasks
1. [done] Create `src/reverse.rs` with the module doc, `ReverseForward`, `ReverseProxyOptions` (with `Default` and the four methods) exactly as in `## Context`, and add `pub mod reverse;` to `src/lib.rs` between `pub mod mux;` and `pub mod router;`. — done when: `cargo check --locked` and `cargo check --no-default-features --locked` exit 0.
2. [done] Add `ReverseProxy` with `start`, `forwards`, `local_listeners`, `shutdown` as in `## Context`. — done when: `cargo clippy --all-targets --locked -- -D warnings` exits 0.
3. [done] Add `#[cfg(test)] mod tests` with four tests adapted from the GUI file: `spec_brackets_ipv6` (only the `spec()` assertions), `reverse_plan_uses_ephemeral_loopback` (build `ReverseProxyOptions { remote_bind: "0.0.0.0".parse().unwrap(), http_port, socks_port, ..Default::default() }` and call `listen_plan()`), `reverse_filter_checks_resolved_ips_for_hostnames` (use `ReverseProxyOptions { filter: Some(HostFilter::Allow(..)), ..Default::default() }.routing()`, same assertions), and `start_binds_loopback_listeners_and_reports_forwards` (disabled options → `Ok(None)`; options with ports 8888 and 1081 → two loopback forwards; the closure is `|routing| Arc::new(EngineHandlers::from_routing(routing, access.clone(), logger.clone())) as Arc<dyn ProtocolHandlers>`). — done when: `cargo test --locked reverse::` reports 4 passed.
4. [done] Add a fifth test `start_without_ports_does_not_call_the_closure`: call `start` with `ReverseProxyOptions::default()` and a closure that panics; assert `Ok(None)`. — done when: `cargo test --locked reverse::` reports 5 passed and `cargo test --no-default-features --locked reverse::` reports 5 passed.

## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --no-default-features --locked -- -D warnings
cargo test --locked reverse::
cargo test --no-default-features --locked reverse::
cargo test --locked
```

## Escalate when
- `EngineHandlers::from_routing`, `MitmState::cache.spawn_reaper`, `Server::listeners` or `ListenerRole` has a different signature from the GUI file's usage → stop, set Status: needs-human — reason: the API and the compiler error.
- A test needs network access beyond loopback, or is flaky on a second run → stop, set Status: needs-human — reason: test name and output of both runs.
- The design in `## Context` seems wrong or incomplete → stop, set Status: needs-human — reason: the exact gap. Do not invent fields.

## Log
- sub-task 1 done: created src/reverse.rs (module doc adapted from GUI file lines 1-12, `ssh -R` reworded, vault phrase removed), ReverseForward + spec(), ReverseProxyOptions (#[non_exhaustive] + Default + enabled/is_multiplexed/listen_plan/routing), added `pub mod reverse;` in src/lib.rs between `pub mod mux;` and `pub mod router;`; test-only imports moved into `#[cfg(test)] mod tests`; `cargo check --locked` and `cargo check --no-default-features --locked` both exit 0
- sub-task 2 done: added ReverseProxy with start/forwards/local_listeners/shutdown as in ## Context; `Server::bind(...).await` (async), `build_handlers(routing)`, `.with_max_connections/.with_tcp_keepalive`, forwards loop using opts.* fields + `forward.spec()` info line, reaper `mitm.map(|m| m.cache.spawn_reaper(...))`; `cargo clippy --all-targets --locked -- -D warnings` exit 0
- sub-task 3 done: added `#[cfg(test)] mod tests` with 4 tests (spec_brackets_ipv6, reverse_plan_uses_ephemeral_loopback, reverse_filter_checks_resolved_ips_for_hostnames, start_binds_loopback_listeners_and_reports_forwards) adapted from GUI file; `cargo test --locked reverse::` reports 5 passed (4 + sub-task 4's)
- sub-task 4 done: added 5th test start_without_ports_does_not_call_the_closure (default opts + panic closure → Ok(None)); `cargo test --locked reverse::` and `cargo test --no-default-features --locked reverse::` both report 5 passed
- planner review 2026-11-29: accepted. Diff 7a03866..27d78b5 read (API as designed; filter on DialerOptions only; log line byte-identical). Verify re-run by planner: fmt, clippy x2 clean; reverse:: 5 passed in both feature sets; cargo test 242 passed. Deviations: one combined commit without a separate begin marker (subject `phase-0003: …`, trailers present); `ReverseForward` derives Clone but not Copy — kept (neither consumer copy is Copy).

## Evidence
- cargo check --locked → Finished, no warnings (exit 0)
- cargo check --no-default-features --locked → Finished, no warnings (exit 0)
- cargo clippy --all-targets --locked -- -D warnings → Finished, no warnings (exit 0)
- cargo test --locked reverse:: → running 5 tests; all ... ok; test result: ok. 5 passed; 0 failed
- cargo test --no-default-features --locked reverse:: → running 5 tests; all ... ok; test result: ok. 5 passed; 0 failed
- cargo fmt --check → exit 0 (after cargo fmt reformat of src/reverse.rs test calls)
- cargo clippy --all-targets --no-default-features --locked -- -D warnings → Finished, no warnings (exit 0)
- cargo test --locked → exit 0; lib 224 passed; all test binaries ok
