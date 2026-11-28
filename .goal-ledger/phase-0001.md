# phase-0001 — RoutingInput::compile and RoutingState::from_router

- Status: done
- Owner: executor
- Depends on: none
- Goal: Add `RoutingInput::compile` (validate and return the compiled `Router`) and `RoutingState::from_router` (build the full state from a compiled router), re-implementing `validate` and `from_input` on top of them, with no behavior change.
- Done when: every command in `## Verify` exits 0, including the two new tests.
- Pattern to follow: `src/routing.rs:518-524` (`RoutingInput::validate`) and `src/routing.rs:1107-1140` (`RoutingState::from_input`)

## Context
`RoutingInput::validate` runs `validate_profiles`, `validate_targets`, `validate_no_self_loop`, then `crate::router::validate::validate_config(self)`, which is `Router::from_input_with_listeners(self, &self.listeners)` with the router thrown away (`Router::from_input` is the same call). `RoutingState::from_input` compiles `Router::from_input(input)` and then builds the registry, forward proxies, timeout, keepalive, and filter from `input` and `opts`. Consumers want the compiled router back from validation and a way to build the state from it.

The planner already decided every line of code. Copy the code blocks below exactly; do not rename anything, change error types or messages, reorder the checks, add `#[cfg(...)]` attributes, or edit any other function. Already verified by the planner: `RoutingError` has `#[from] RouterError` (so `?` converts), `router::validate` is a `pub mod` (no dead-code warning when `validate_config` loses its only caller), `KeepaliveSettings` derives `PartialEq`, and `Router`, `DialerOptions`, `test_support` are already in scope in `src/routing.rs` and its `mod tests` (`use super::*;`). No new `use` lines are needed.

## Scope
- In: `src/routing.rs`
- Out: every other file (`src/router/`, `src/test_support.rs`, `Cargo.toml`, `Cargo.lock`, `DOX.md`, `docs/`)

## Sub-tasks
1. [done] In `src/routing.rs`, find `pub fn validate(&self) -> Result<(), RoutingError> {` (line 518, inside `impl RoutingInput`). Keep its three-line doc comment (lines 515-517). Replace the five body lines 519-523 (`self.validate_profiles()?;` through `Ok(())`) with the single line `self.compile().map(|_| ())`. Then insert Block 1 directly above that doc comment (line 515), separated by one blank line — done when: `cargo test --locked` passes.
   Block 1:
   ```rust
       /// Validate exactly like [`Self::validate`] and return the compiled [`Router`], so a caller
       /// that validates and then routes compiles the rules once instead of twice.
       pub fn compile(&self) -> Result<Router, RoutingError> {
           self.validate_profiles()?;
           self.validate_targets()?;
           self.validate_no_self_loop()?;
           Ok(Router::from_input(self)?)
       }
   ```
2. [done] In `src/routing.rs`, find `pub fn from_input(` inside `impl RoutingState` (about line 1117 after sub-task 1; its first body line is `let router = Router::from_input(input)?;`). Replace the whole `from_input` function (its doc comment through its closing `}`) with Block 2. The body of `from_router` in Block 2 is the old `from_input` body minus its first line; if the old body differs from Block 2 in any line other than that first line, stop and escalate (see `## Escalate when`) — done when: `cargo test --locked` passes and `grep -c 'pub fn from_router' src/routing.rs` prints `1`.
   Block 2:
   ```rust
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
   ```
3. [done] In the `#[cfg(test)] mod tests` block that starts at `mod tests {` near line 1380 of `src/routing.rs` (the one whose first helper is `fn state(text: &str) -> RoutingState`), append Block 3 just before that module's final closing `}` (the last line of the file region for that module) — done when: `cargo test --locked compile_matches_validate` and `cargo test --no-default-features --locked compile_matches_validate` both report `1 passed`.
   Block 3:
   ```rust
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
   ```
4. [done] Directly after Block 3, append Block 4 inside the same `mod tests` — done when: `cargo test --locked from_router_matches_from_input` and `cargo test --no-default-features --locked from_router_matches_from_input` both report `1 passed`.
   Block 4:
   ```rust
       #[test]
       fn from_router_matches_from_input() {
           let input = test_support::input(
               "[profiles.p]\ntype = \"http\"\nhost = \"10.0.0.1\"\nport = 3128\n\
                [profiles.s]\ntype = \"https\"\nhost = \"proxy.example\"\nport = 443\n\
                [routing]\ndefault = \"p\"\n",
           );
           let a = RoutingState::from_input(&input, DialerOptions::default()).unwrap();
           let b = RoutingState::from_router(input.compile().unwrap(), &input, DialerOptions::default())
               .unwrap();
           let keys = |s: &RoutingState| s.forward_proxies.keys().cloned().collect::<Vec<_>>();
           assert_eq!(keys(&a), vec!["p".to_string(), "s".to_string()]);
           assert_eq!(keys(&a), keys(&b));
           assert_eq!(a.connect_timeout, b.connect_timeout);
           assert_eq!(a.keepalive, b.keepalive);
           assert_eq!(a.filter.is_some(), b.filter.is_some());
           assert_eq!(a.router.profile_count(), b.router.profile_count());
       }
   ```
5. [done] Run `cargo fmt` (it may re-wrap Blocks 2-4; that is expected and allowed), then run every command in `## Verify` in order and record each result in `## Evidence` — done when: all of them exit 0.

## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --no-default-features --locked -- -D warnings
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo test --no-default-features --locked
cargo test --all-features --locked
python3 scripts/check-pure-rust-crypto.py
git diff --exit-code HEAD -- src/router src/test_support.rs Cargo.toml Cargo.lock DOX.md docs
```

## Escalate when
- An existing (not new) test fails after sub-task 1 or 2 → stop, set Status: needs-human — reason: name the test and paste the failure (the change must not alter behavior).
- The old `from_input` body differs from Block 2's `from_router` body in any line other than the dropped `let router = Router::from_input(input)?;` → stop, set Status: needs-human — reason: paste both versions.
- A new test (Block 3 or 4) fails, or clippy reports a warning you cannot fix by applying exactly the change clippy suggests inside the new code → stop, set Status: needs-human — reason: paste the failure. Do not weaken or delete assertions.

## Log
- sub-task 1 done: added RoutingInput::compile, validate() now compile().map(|_| ())
- sub-task 2 done: re-implemented from_input via from_router (from_input calls Self::from_router)
- sub-task 3 done: added compile_matches_validate test (default + no-default features pass)
- sub-task 4 done: added from_router_matches_from_input test (default + no-default features pass)
- sub-task 5 done: cargo fmt applied; all ## Verify commands exit 0

## Evidence
- src/routing.rs: inserted `RoutingInput::compile` above `validate` (Block 1) and replaced `validate` body with `self.compile().map(|_| ())` — done when `cargo test --locked` passes
- cargo test --locked → 232 passed (214+5+4+6+2+1), 0 failed, no error or warnings
- src/routing.rs: replaced `RoutingState::from_input` body (kept doc comment) and appended `RoutingState::from_router` (Block 2); `from_input` now calls `Self::from_router` — done when `cargo test --locked` passes and `grep -c 'pub fn from_router' src/routing.rs` prints 1
- grep -c 'pub fn from_router' src/routing.rs → 1
- cargo test --locked → 232 passed (214+5+4+6+2+1), 0 failed, no error or warnings
- src/routing.rs: appended `compile_matches_validate` test (Block 3) to `mod tests` — done when `cargo test --locked compile_matches_validate` and `cargo test --no-default-features --locked compile_matches_validate` both report 1 passed
- cargo test --locked compile_matches_validate → test routing::tests::compile_matches_validate ... ok; test result: ok. 1 passed
- cargo test --no-default-features --locked compile_matches_validate → test routing::tests::compile_matches_validate ... ok; test result: ok. 1 passed
- src/routing.rs: appended `from_router_matches_from_input` test (Block 4) after Block 3 in `mod tests` — done when `cargo test --locked from_router_matches_from_input` and `cargo test --no-default-features --locked from_router_matches_from_input` both report 1 passed
- cargo test --locked from_router_matches_from_input → test routing::tests::from_router_matches_from_input ... ok; test result: ok. 1 passed
- cargo test --no-default-features --locked from_router_matches_from_input → test routing::tests::from_router_matches_from_input ... ok; test result: ok. 1 passed
- cargo fmt (re-wrote the two new test blocks; line continuations in Block 4 preserved) then cargo fmt --check → OK
- Verify: cargo fmt --check → OK
- Verify: cargo clippy --all-targets --locked -- -D warnings → EXIT 0, 0 warnings
- Verify: cargo clippy --all-targets --no-default-features --locked -- -D warnings → EXIT 0, 0 warnings
- Verify: cargo clippy --all-targets --all-features --locked -- -D warnings → EXIT 0, 0 warnings
- Verify: cargo test --locked → EXIT 0 (e.g. lib 215 passed; new tests present)
- Verify: cargo test --no-default-features --locked → EXIT 0 (lib 202 passed)
- Verify: cargo test --all-features --locked → EXIT 0 (lib 256 passed)
- Verify: python3 scripts/check-pure-rust-crypto.py → PURE_RUST_CRYPTO_OK, EXIT 0
- Verify: git diff --exit-code HEAD -- src/router src/test_support.rs Cargo.toml Cargo.lock DOX.md docs → EXIT 0 (no out-of-scope changes)
