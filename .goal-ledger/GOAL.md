# GOAL — Engine v0.8.0: optimization follow-ups F-03 to F-08

## Goal
- Goal ID: 20261129-engine-v0-8-0
- Outcome: rusty-conduit-engine carries the engine side of roadmap follow-ups F-03 (shared CLI flag macro), F-04 (shared `ReverseProxy`), F-06 (compiled filter on direct dials), F-05 (`#[non_exhaustive]` option structs), F-07 (`PinnedRouting` by value, plus dropping the dead `with_mitm` parameter) and F-08 (indexed URL and mixed rule lists), verified against all four consumers before release, and is ready to tag `v0.8.0`.
- Done when: the Full verification command exits 0 on the work branch; every phase `## Verify` passes; phase-0006 shows each of the four consumers passing its own gate against the work-branch engine, with byte-identical `--help` output for the three CLIs; `Cargo.toml` says `version = "0.8.0"`; `docs/DIVERGENCE-LEDGER.md`, `docs/TODO.md` and `DOX.md` describe every change.
- Goal status: completed
- Goal status meaning: drafting | approved | executing | blocked-on-human | in-review | awaiting-acceptance | completed | abandoned
- Last completed phase: phase-0007

## Execution
- Execution mode: delegated
- Planner tier: Claude Code (Fable 5); design phases may use a herdr-subagent running `claude --model opus --effort medium`
- Executor tier: opencode Ornith apex (`remote-lm/ornith-1.5-35b-a3b-apex-mtp`) via the herdr-subagent skill
- Full verification: cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --no-default-features --locked -- -D warnings && cargo clippy --all-targets --all-features --locked -- -D warnings && cargo test --locked && cargo test --no-default-features --locked && cargo test --all-features --locked && python3 scripts/check-pure-rust-crypto.py

## Git
- Repository: yes
- Strategy: isolated-branch
- Starting branch: main
- Work branch: goal/20261129-engine-v0-8-0
- Baseline commit: bc6985903de6fc2ed2a2101b2fec3f217e3ca529
- Starting upstream at start: origin/main@bc6985903de6fc2ed2a2101b2fec3f217e3ca529
- Work upstream at start: none

## Phases
- [done] phase-0001 — F-06: compiled destination filter on direct dials
- [done] phase-0002 — Breaking API: F-07 PinnedRouting, with_mitm flag, F-05 non_exhaustive
- [done] phase-0003 — F-04: engine ReverseProxy
- [done] phase-0004 — F-08: index URL rules and mixed rule lists
- [done] phase-0005 — F-03: shared CLI flag macro in cli-support
- [done] phase-0006 — Consumer compatibility check against the work branch
- [done] phase-0007 — Divergence ledger, docs, and version 0.8.0

## Handoff
- Current position: completed
- Next role: planner
- Next action: none
- Last verified evidence: Gate D Full verification exit 0 (tests 243 / 228 / 288)
- Blockers: none

## Review
- Reviewed by: planner, Claude Code (Fable 5), 2026-11-29
- Verification result: pass — Full verification exit 0: fmt; clippy default / no-default-features / all-features clean; tests 243 / 228 / 288 passed, 0 failed; PURE_RUST_CRYPTO_OK. Consumers (phase-0006): rusty-conduit 98, rusty-conduit-ssh 179, rusty-conduit-switch 141, rusty-conduit-gui 663 Rust + 103 UI tests pass on the work-branch engine; 11/11 CLI help outputs byte-identical to main
- Diff reviewed: bc69859..HEAD, 37 non-ledger paths (+1862 / −398); every phase diff read in full at its acceptance (phases 0001–0003 and 0007 executor diffs, 0004–0006 planner patches); all paths within a phase's Scope: In except the finding below
- Findings: (1) fixed — phase-0001 test comments wrongly said the accept loop makes the dial return (phase-0001 fix-up 6); (2) accepted — phase-0002 also edited src/http/forward.rs and src/http/tunnel.rs, outside its explicit In list, with the same allowed call-site edits (`route.as_ref()` → `&route`); (3) open, user decision — executor close commit 8e8aff7 has no Goal-ID/Goal-Phase trailers, so the validator reports 1 error and automatic squash is unavailable; a `git merge --squash` into main (the workspace's merge pattern) removes it; (4) note — phase-0003 was one combined commit without a begin marker; (5) note for the consumer goals — the non_exhaustive port in rusty-conduit-switch and the GUI used `{ let mut x = T::default(); …; x }` block expressions (scratch converter); consumers may prefer the let-binding form used in rusty-conduit

## Log
- created ledger with 7 phases (consumer adoption is a separate goal per consumer repo after the v0.8.0 tag is pushed)
- route_bench baseline at bc69859 (release, macOS dev machine): N=5000 host 70 ns, wildcard 84 ns (compile 147 ms), mixed 29 500 ns, url 45 194 ns per route
- Gate A approved by user 2026-11-29: include F-05 (folded into phase-0002; ReverseProxyOptions also non_exhaustive); F-03 may add clap as a dev-dependency only; branch goal/20261129-engine-v0-8-0
- Gate B: created goal/20261129-engine-v0-8-0 from main at bc69859; replaced the completed 20261129-engine-import-color ledger (kept in history)
- Gate C: execution started; phase-0001 delegated to opencode Ornith apex (herdr sub-f06)
- phase-0001 done: F-06 compiled destination filter on direct dials — `connect_upstream_compiled` + `DialFilter` in src/net.rs, `CompiledFilter` in DirectDialer, equivalence + refusal tests; fmt/clippy/test all exit 0
- phase-0001 accepted by planner after diff review and Verify re-run; F-08 and F-03 designs prototyped and approved (logged in phase-0004 / phase-0005); phase-0002 delegated to the same opencode session
- phase-0002 done: F-07 `PinnedRouting` (State/Custom) returned by `RouteResolver::pin` and all impls; `PinnedState` removed; `EngineHandlers::with_mitm` takes only the interceptor; F-05 `#[non_exhaustive]` on 9 option/CLI structs; consumer test/example literals rewritten to `default()`+fields; fmt/clippy/test all exit 0
- phase-0002 accepted by planner; executor close commit 8e8aff7 lacks Goal-ID/Goal-Phase trailers (validator error, accepted as known until the user decides on rewording; no amend/rebase done); phase-0003 delegated
- phase-0003 done: F-04 engine ReverseProxy — new `pub mod reverse` (src/reverse.rs): ReverseForward::spec, #[non_exhaustive] ReverseProxyOptions (Default + enabled/is_multiplexed/listen_plan/routing), ReverseProxy::start(opts, mitm, logger, build_handlers) binding an ephemeral-loopback Server over `direct` with the filter on DialerOptions, reaper via MitmState cache; 4 adapted tests + 1 no-closure test; fmt/clippy/test all exit 0
- phase-0003 accepted by planner; phase-0004 begun by planner
- phase-0004 done by planner
- ledger repair: planner design/progress lines for phase-0004 and phase-0005 had been appended inside ## Sub-tasks (helper matched a backticked `## Log` in sub-task text); moved verbatim to ## Log / ## Evidence
- phase-0005 begun by planner
- phase-0005 done by planner
- phase-0006 begun by planner
- phase-0006 done by planner; phase-0007 delegated to opencode Ornith
- phase-0007 done by executor: version bumped to 0.8.0 (Cargo.toml + Cargo.lock); DIVERGENCE-LEDGER.md M-23..M-28; TODO.md routing/with_mitm bullets collapsed/removed; DOX.md reverse + RuleIndex + CompiledFilter entries; release notes at /tmp/rce-v080-release-notes.md; Verify exits 0 (fmt/clippy/test 288/0); executor close commit will carry Goal-ID/Goal-Phase trailers
- phase-0007 accepted by planner; Gate D started; Gate D finding 1 (phase-0001 test comments) fixed as phase-0001 fix-up sub-task 6
- Gate D passed (planner); goal awaiting user acceptance
- 2026-11-29 user accepted the result and chose a squash merge into main (finding 3 resolved by the squash: commit 8e8aff7 does not reach main); v0.8.0 tag and push approved; ledger completed
