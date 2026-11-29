# phase-0005 — F-03: shared CLI flag macro in cli-support

- Status: done
- Owner: planner
- Depends on: phase-0002
- Goal: the 26 family-wide flags locked by each CLI's `tests/cli_contract.rs` (`SHARED_FLAGS`) are declared once, in a `macro_rules!` macro exported by the engine behind `cli-support`, that each CLI expands with its own env prefix and help variants.
- Done when: `rusty_conduit_engine::shared_cli_flags!` exists behind `cli-support`; the engine has no normal `clap` dependency (`cargo tree -e normal --all-features -i clap` finds nothing); the engine's own macro test expands it for all three CLI variants and asserts the same names, value names, env vars, and help texts as the three `SHARED_FLAGS` tables; `## Verify` exits 0. The consumer-side proof (each CLI's contract test unchanged and `--help` byte-identical) is phase-0006.
- Pattern to follow: `/Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit/src/config.rs:124` (`CliArgs`): the field attributes to reproduce; `rusty-conduit/tests/cli_contract.rs:13` (`SHARED_FLAGS`): the contract the macro must meet.

## Context
Design phase (planner, or a herdr-subagent running `claude --model opus --effort medium`). User decision at Gate A (2026-11-29): `clap` may be added to the engine under `[dev-dependencies]` only, for the macro's own test; the macro's expansion uses the consumer's own `::clap`, so the normal graph stays clap-free. This phase rewrites the engine `DOX.md` Project Contract sentence "Never add `clap`, `notify`, or a non-dev `toml` dependency." to "Never add `notify`, or a non-dev `clap` or `toml` dependency; `cli-support`'s `shared_cli_flags!` expands against the consumer's own `clap`." Known variation to cover: env prefix (`RUSTY_CONDUIT_`, `RUSTY_CONDUIT_SSH_`, `RUSTY_CONDUIT_SWITCH_`, built with `concat!`); rusty-conduit-ssh help variants for `tcp-keepalive`, `allow`, `block` (macro arguments with defaults); `config` is `global = true`; `mitm-ca-passphrase` uses `hide_env_values`; switch's deprecated hidden aliases (`--tcp-keepalive-idle`, `--mitm-cert-cache-max`) stay in switch, outside the macro. Duration parsing must not require each CLI to name `humantime`: the macro refers to an engine function (for example `cli_support::parse_duration`, re-using the engine's existing `humantime` dependency). Open design questions to settle in sub-task 1: whether one flattened struct changes `--help` order in any CLI (if so: several macro groups, or `display_order`), and how field access paths change (`args.bind` → `args.shared.bind`).

## Scope
- In: `src/cli_support/` (new `flags.rs` and `mod.rs` re-exports), `Cargo.toml` (`clap` under `[dev-dependencies]` only), `Cargo.lock`, `tests/cli_flags.rs` (new), `DOX.md` (the one Project Contract sentence quoted in `## Context`)
- Out: every consumer repository (phase-0006 works in scratch worktrees only), `src/cli_support/file.rs` behavior, every docs file (phase-0007)

## Sub-tasks
1. [done] Design: macro name and arguments, generated struct name(s) and fields, help-order strategy, duration parser location, and the migration recipe for each CLI. Record it in `## Log` with an "approved" line. — done when: the design is approved in `## Log`.
2. [done] Implement the macro and the engine-side duration parser. — done when: `cargo check --features cli-support --locked` and `cargo check --no-default-features --locked` exit 0.
3. [done] Add the macro test expanding all three variants and asserting each `SHARED_FLAGS` table verbatim (copy the three tables from the CLIs' `tests/cli_contract.rs`). — done when: `cargo test --all-features --locked --test cli_flags` exits 0.
4. [done] Confirm the normal dependency graph is clap-free. — done when: `cargo tree -e normal --all-features -i clap --locked` exits non-zero or prints nothing.

## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo clippy --all-targets --no-default-features --locked -- -D warnings
cargo test --all-features --locked
! cargo tree -e normal --all-features -i clap --locked 2>/dev/null | grep -q clap
```

## Escalate when
- Help order or rendered help cannot be kept byte-identical in some CLI with any macro layout → stop, set Status: needs-human — reason: the CLI and the smallest visible difference; the user decides whether that change is acceptable.
- The design needs `clap` in the engine's normal dependency graph → stop, set Status: needs-human — reason: why.

## Log
- design (planner, 2026-11-29; prototyped in a scratch worktree from 8e7b775, patch /tmp/rce-v080-patches/f03.patch): `#[macro_export] macro_rules! shared_cli_flags` in new `src/cli_support/flags.rs`; arms `(env_prefix = "…")` and `(env_prefix = "…", reverse_proxy = true)` (ssh help texts for --tcp-keepalive, --allow, --block). It defines four `::clap::Args` structs in the caller, one per contiguous run of shared flags in every CLI's help order, so flattening each in place keeps --help order: `SharedConfigFlag` (config, global), `SharedListenFlags` (bind, http-port, socks-port), `SharedConnectionFlags` (max-connections, tcp-keepalive x3, allow, block), `SharedMitmLogFlags` (mitm-* , socks-block-web, error-page, log-level, log-format, http-access-log, socks-log). Env via `concat!(prefix, NAME)`, help via `help = "…"` with the exact rendered texts (no long help, as today); types via `$crate::filter::FilterRule`, `$crate::logging::{LogLevel, LogFormat}`; durations via new `cli_support::flags::parse_duration` (engine humantime). Field types must be written as bare `Option<…>`/`Vec<…>` (clap derive only recognizes one-segment paths). `SharedMitmLogFlags` has a hand-written Debug that redacts mitm_ca_passphrase (the CLIs' derived Debug printed it: divergence entry). Switch's hidden deprecated aliases stay in switch. Field paths in the CLIs change (`args.bind` → `args.listen.bind`).
- design approved by planner; prototype: tests/cli_flags.rs (4 tests: plain, switch prefix, ssh variant against the CLIs' SHARED_FLAGS tables incl. order and env vars; parsing + redacted Debug) pass; clap only under [dev-dependencies] (Cargo.lock adds 15 packages, changes none); `cargo tree -e normal --all-features -i clap` prints nothing; full matrix and PURE_RUST_CRYPTO_OK green.
- planner begins phase-0005: sub-task 1 done by the approved design; implementing by applying /tmp/rce-v080-patches/f03.patch
- sub-tasks 2-4 done: patch applied cleanly (Cargo.toml dev-dependency clap, Cargo.lock +15 packages, DOX.md contract sentence, src/cli_support/{mod.rs,flags.rs}, tests/cli_flags.rs)

## Evidence
- cargo fmt --check; cargo clippy --all-targets [default|--all-features|--no-default-features] --locked -- -D warnings → all exit 0
- cargo check --features cli-support --locked; cargo check --no-default-features --locked → exit 0
- cargo test --all-features --locked → 288 passed, 0 failed; --test cli_flags → 4 passed
- cargo tree -e normal --all-features -i clap --locked → nothing (clap is dev-only)
- python3 scripts/check-pure-rust-crypto.py → PURE_RUST_CRYPTO_OK
