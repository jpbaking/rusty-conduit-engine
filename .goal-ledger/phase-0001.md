# phase-0001 — ImportedProfile::color

- Status: done
- Owner: executor
- Depends on: none
- Goal: Add `color: Option<String>` to `ImportedProfile` and set it from the AirSwitch FixedProfile's `color` on every profile `convert_fixed` emits, with a test.
- Done when: every command in `## Verify` exits 0, including the new test `fixed_profile_color_is_kept`.
- Pattern to follow: `src/import/airswitch.rs` `convert_fixed` (the three `ImportedProfile { key, comments, config }` literals) and the test `per_scheme_fixed_profile_becomes_composite`

## Context
The GUI importer keeps each AirSwitch FixedProfile's `color` (for example `#99ccee`, ignored when empty) on the profile and on every per-scheme sub-profile. The engine importer reads the same JSON but drops it. The planner decided the exact code below. Do not render the color to TOML (`render_toml` in `src/import/mod.rs` stays unchanged) and change nothing else.

## Scope
- In: `src/import/airswitch.rs`, `src/import/mod.rs` (the one test literal in sub-task 3 only)
- Out: every other file, every other part of `src/import/mod.rs` (`render_toml`, `render_profile`)

## Sub-tasks
1. [done] In `src/import/airswitch.rs`, in `pub struct ImportedProfile`, insert Block 1 directly after the line `    pub comments: Vec<String>,` (before `    pub config: ProfileConfig,`) — done when: `grep -c 'pub color: Option<String>,' src/import/airswitch.rs` prints `1` (the build fails until sub-task 3).
   Block 1:
   ```rust
       /// The AirSwitch FixedProfile's `color` (for example `#99ccee`), if set. Not written to
       /// TOML; kept for embedders that show it.
       pub color: Option<String>,
   ```
2. [done] In `src/import/airswitch.rs`, in `fn convert_fixed(&mut self, name: &str, v: &Value, slug: &str) -> Leaf`: (a) insert the line `        let color = str_field(v, "color").filter(|c| !c.is_empty()).map(str::to_string);` directly after its first line `        let header = format!("Imported from AirSwitch profile {name:?}");`; (b) in each of the three `ImportedProfile { ... }` literals inside `convert_fixed` (the plain profile, the per-scheme `subs.push(ImportedProfile {`, and the composite `self.out_profiles.push(ImportedProfile {` near the end), add the line `color: color.clone(),` directly after the `comments,` line, at the same indentation as `comments,` — done when: `grep -c 'color: color.clone(),' src/import/airswitch.rs` prints `3`.
3. [done] In `src/import/mod.rs`, in the test literal `profiles: vec![ImportedProfile {` (about line 389), add the line `color: None,` directly after `comments: Vec::new(),` at the same indentation — done when: `cargo test --locked --features import import::` passes.
4. [done] In `src/import/airswitch.rs`, in the `#[cfg(test)] mod tests`, insert Block 2 directly after the closing `}` of the test `per_scheme_fixed_profile_becomes_composite` (with one blank line before it) — done when: `cargo test --locked --features import fixed_profile_color_is_kept` reports `1 passed`.
   Block 2:
   ```rust
       #[test]
       fn fixed_profile_color_is_kept() {
           let imp = conv(
               r##"{"+Corp":{"name":"Corp","profileType":"FixedProfile","color":"#99ccee",
                   "fallbackProxy":{"scheme":"http","host":"10.0.0.2","port":3128}},
                   "+Split":{"name":"Split","profileType":"FixedProfile","color":"#ffcc00",
                   "proxyForHttp":{"scheme":"http","host":"h","port":8080},
                   "fallbackProxy":{"scheme":"socks5","host":"f","port":1080}},
                   "+Plain":{"name":"Plain","profileType":"FixedProfile","color":"",
                   "fallbackProxy":{"scheme":"http","host":"10.0.0.3","port":3128}}}"##,
           );
           let color = |key: &str| {
               imp.profiles
                   .iter()
                   .find(|p| p.key == key)
                   .unwrap_or_else(|| panic!("no profile {key}"))
                   .color
                   .clone()
           };
           assert_eq!(color("corp").as_deref(), Some("#99ccee"));
           assert_eq!(color("split").as_deref(), Some("#ffcc00"));
           assert_eq!(color("split_http").as_deref(), Some("#ffcc00"));
           assert_eq!(color("split_fallback").as_deref(), Some("#ffcc00"));
           assert_eq!(color("plain"), None);
       }
   ```
5. [done] Run `cargo fmt` (it may re-wrap Block 2; that is expected), then every command in `## Verify` — done when: all exit 0.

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
test "$(grep -c 'color: color.clone(),' src/import/airswitch.rs)" = 3
git diff --exit-code HEAD -- Cargo.toml Cargo.lock DOX.md docs src/routing.rs src/router src/cli_support
```

## Escalate when
- One of the three `ImportedProfile {` literals in `convert_fixed` cannot be found, or a fourth `ImportedProfile {` literal outside tests exists → stop, set Status: needs-human — reason: paste `grep -n 'ImportedProfile {' src/import/*.rs`.
- An existing test fails → stop, set Status: needs-human — reason: name the test and paste the failure.
- The new test fails → stop, set Status: needs-human — reason: paste the failure. Do not weaken assertions.

## Log
- (append-only, one line per event)
- phase-0001: added `color: Option<String>` to `ImportedProfile`, set it from the FixedProfile's `color` in all three `convert_fixed` literals, added `color: None` to the mod.rs test literal, added `fixed_profile_color_is_kept` test; all Verify commands pass (257 tests with all features, clippy clean, fmt check clean)- planner accepted phase-0001 (claude ornith): diff identical to the planner trial; Full verification re-run (clippy x3 clean; tests 234 / 219 / 275; PURE_RUST_CRYPTO_OK)

## Evidence
- grep -c 'pub color: Option<String>,' src/import/airswitch.rs → 1
- grep -c 'color: color.clone(),' src/import/airswitch.rs → 3
- cargo test --locked --features import import:: → ok. 22 passed; 0 failed
- cargo test --locked --features import fixed_profile_color_is_kept → ok. 1 passed; 0 failed
- cargo fmt → exit 0
- cargo fmt --check → exit 0
- cargo clippy --all-targets --locked -- -D warnings → exit 0
- cargo clippy --all-targets --no-default-features --locked -- -D warnings → exit 0
- cargo clippy --all-targets --all-features --locked -- -D warnings → exit 0
- cargo test --locked → exit 0 (216 passed in main lib)
- cargo test --no-default-features --locked → exit 0 (202 passed in main lib)
- cargo test --all-features --locked → exit 0 (257 passed in main lib)
- test "$(grep -c 'color: color.clone(),' src/import/airswitch.rs)" = 3 → exit 0
- git diff --exit-code HEAD -- Cargo.toml Cargo.lock DOX.md docs src/routing.rs src/router src/cli_support → exit 0
- python3 scripts/validate_goal_ledger.py → valid (2 phases, 0 warnings)
