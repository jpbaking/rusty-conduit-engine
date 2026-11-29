# phase-0006 — Consumer compatibility check against the work branch

- Status: done
- Owner: planner
- Depends on: phase-0003, phase-0004, phase-0005
- Goal: prove, before tagging, that all four consumers build and pass their own gates on the work-branch engine after adopting its API changes, and save those ports as patches for the later consumer goals.
- Done when: for each of `rusty-conduit`, `rusty-conduit-ssh`, `rusty-conduit-switch` and `rusty-conduit-gui`, a scratch worktree with the engine patched to this work branch passes that repository's documented gate; the three CLIs' `cli_contract.rs` tests are unchanged and their `--help` output (top level and every subcommand) is byte-identical to `main`; patches are saved under `/tmp/rce-v080-consumer-patches/<repo>.patch`; results are in `## Evidence`.
- Pattern to follow: `docs/OPTIMIZATION.md` in the workspace (section 3, "Coaching a small executor" and the GUI gate): scratch worktree with its own `CARGO_TARGET_DIR`.

## Context
Nothing is committed in a consumer repository during this goal; consumer adoption is one goal per consumer after `v0.8.0` is tagged and pushed (pushing needs the user). Point a consumer at the local engine without editing its manifest: `cargo --config 'patch."https://github.com/jpbaking/rusty-conduit-engine".rusty-conduit-engine.path="<engine worktree>"' ...` (the engine version is still compatible with the consumers' `tag` pins because a git patch replaces the source). Ports to make: drop the second `with_mitm` argument (rusty-conduit, rusty-conduit-switch, GUI `proxy_manager.rs`, `tunnel_manager.rs`, `reverse.rs`); replace the ssh and GUI `reverse.rs` cores with `rusty_conduit_engine::reverse` (keep each consumer's config adapter, MITM construction and `ReverseForward` call sites; the GUI keeps `to_remote_forward` as a free function); adopt `shared_cli_flags!` in the three CLIs; rewrite consumer struct literals of the structs phase-0002 marked `#[non_exhaustive]` (about 40 sites, mostly `ServerOptions`, `MitmOptions`, `RoutingInput`, `DialerOptions`) and of `ReverseProxyOptions` as default-then-assign. If a port shows an engine API mistake, fix it in the engine first (new numbered phase or fix-up sub-task), then repeat.

## Scope
- In: engine fix-ups only when a consumer port proves an API defect; scratch worktrees under `/tmp`; `/tmp/rce-v080-consumer-patches/`
- Out: commits in any consumer repository; consumer `Cargo.toml` pins

## Sub-tasks
1. [done] Capture `main` `--help` output for the three CLIs (top level and each subcommand) into `/tmp/rce-v080-consumer-patches/help-before/`. — done when: one file per command exists.
2. [done] Port and gate `rusty-conduit`. — done when: its CI checks pass with the patched engine and help output diffs empty.
3. [done] Port and gate `rusty-conduit-switch`. — done when: same as sub-task 2.
4. [done] Port and gate `rusty-conduit-ssh` (shared flags and `ReverseProxy`). — done when: same as sub-task 2, and its reverse-proxy tests pass.
5. [done] Port and gate `rusty-conduit-gui` (`with_mitm`, `ReverseProxy`) with the full GUI gate from the workspace `docs/OPTIMIZATION.md`, adding the `--config` patch to each cargo command. — done when: the gate exits 0.
6. [done] Save each port as `/tmp/rce-v080-consumer-patches/<repo>.patch` and remove the scratch worktrees. — done when: four patch files exist and `git worktree list` in each consumer shows no scratch entry.

7. [done] Fix-up (engine API defect found by the rusty-conduit-ssh port): `ReverseForward` must derive `Copy` as phase-0003's design said; ssh's own `ReverseForward` is `Copy` and its code relies on it. — done when: `grep -q 'derive(Debug, Clone, Copy, PartialEq, Eq)]' src/reverse.rs` and `cargo test --locked reverse::` pass.
## Verify
```sh
test "$(ls /tmp/rce-v080-consumer-patches/*.patch | wc -l)" -eq 4
for d in /tmp/rce-v080-consumer-patches/help-after/*; do diff -u "/tmp/rce-v080-consumer-patches/help-before/$(basename "$d")" "$d" || exit 1; done
```

## Escalate when
- A consumer needs a user-visible change to adopt the engine (help text, flag behavior, log output) → stop, set Status: needs-human — reason: the repo and the visible difference.
- A consumer's gate fails for a reason unrelated to the engine (for example a flaky network test that also fails on its `main`) → record it with evidence from `main`, and ask the user whether to accept it.

## Log
- planner begins phase-0006; sub-task 1 done earlier from main builds (help-before: 11 files: --help and -h per CLI, plus each subcommand --help)
- rusty-conduit port done (sub-task 2); fix-up sub-task 7 added and done: ReverseForward derives Copy (phase-0003 log said neither consumer copy is Copy — wrong for rusty-conduit-ssh, whose ReverseForward is Copy)
- rusty-conduit-switch port done (sub-task 3): 9 non_exhaustive literals rewritten as default-then-assign block expressions; tests/mitm_proxy.rs passed a real flag to with_mitm → now `.with_mitm(..)` plus `if cfg.socks_block_web { handlers = handlers.with_socks_block_web(); }`; shared flags flattened in 4 groups, hidden deprecated aliases (--tcp-keepalive-idle, --mitm-cert-cache-max) moved just after their group (not shown in help)
- rusty-conduit-gui port done (sub-task 5): 10 non_exhaustive literals; 2 with_mitm calls; crates/conduit-runtime/src/reverse.rs is now an adapter over rusty_conduit_engine::reverse (reverse_options(&EngineConfig), free fn to_remote_forward, ReverseProxy wrapper building MITM state from the vault PEM and the GUI handler setup as the closure; test-only reverse_listen_plan / reverse_routing moved into its tests). Behavior notes for the GUI goal: reverse MITM state is now built before the reverse routing (only the order of two startup error messages could differ); with reverse_enabled = true and both ports 0 the engine returns Ok(None) instead of binding nothing
- scratch method note: `cargo --config <patch> clippy` loses the patch (clippy is an external subcommand); each scratch worktree uses an untracked .cargo/config.toml patch instead; consumer gates run without --locked (the patch changes Cargo.lock), Cargo.lock excluded from saved patches
- rusty-conduit-ssh port (sub-task 4) delegated as a non-ledger helper task to the opencode Ornith session with an exact recipe; planner reviewed the diff (reverse.rs adapter as specified, ssh::ReverseForward re-exported from the engine, flags in 4 groups with reverse_* kept between connection and mitm_log) and re-ran the gate
- sub-task 6 done: four patches saved; all scratch worktrees (4 consumers + 2 engine prototypes) removed; the temporary `.cargo/` line in rusty-conduit's local .git/info/exclude removed

## Evidence
- /tmp/rce-v080-consumer-patches/help-before/ → 11 files from main builds of rusty-conduit, rusty-conduit-ssh, rusty-conduit-switch (env -i, COLUMNS=100 for --help)
- rusty-conduit scratch (7a3b6db + engine patch via .cargo/config.toml): cargo fmt --check, cargo clippy --all-targets -D warnings → clean; cargo test → 98 passed, 0 failed (cli_contract unchanged); PURE_RUST_CRYPTO_OK; --help, -h, validate --help byte-identical to main (cmp); patch /tmp/rce-v080-consumer-patches/rusty-conduit.patch (447 lines, Cargo.lock excluded)
- rusty-conduit-switch scratch (1d00f7f + engine patch): cargo fmt --check, cargo clippy --all-targets -D warnings → clean; cargo test → 141 passed, 0 failed (cli_contract unchanged); PURE_RUST_CRYPTO_OK; --help, -h, validate/test-route/import-airswitch --help byte-identical to main (5 files, cmp); patch rusty-conduit-switch.patch (627 lines)
- rusty-conduit-gui scratch (171db3c + engine patch): cargo clippy --workspace --all-targets -D warnings → exit 0; cargo test --workspace → 663 passed, 0 failed; PURE_RUST_CRYPTO_OK; RELEASE_CONFIG_OK; tray cfg check OK; commands::tests::every_ → 3 passed; npm run check OK; npm test → 103 pass, 0 fail; npm run build OK; git diff --exit-code src-tauri/ui/dist → unchanged; patch rusty-conduit-gui.patch
- rusty-conduit-ssh scratch (4aaf2ea + engine patch): cargo fmt --check, cargo clippy --all-targets -D warnings → clean; cargo test → 179 passed, 0 failed (cli_contract and tests/ unchanged); PURE_RUST_CRYPTO_OK; --help, -h, validate --help byte-identical to main; patch rusty-conduit-ssh.patch (635 lines)
- phase Verify → 4 patch files; diff -u of all 11 help-before/help-after pairs → empty; VERIFY_OK
- git worktree list in each consumer and the engine → no rce-v080 / rce-f0x scratch entries
