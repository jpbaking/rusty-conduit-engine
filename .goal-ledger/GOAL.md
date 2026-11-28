# GOAL — Engine: compile routing once (RoutingInput::compile, RoutingState::from_router)

## Goal
- Goal ID: 20261129-engine-compile-once
- Outcome: consumers can validate and compile a routing configuration in one step (`RoutingInput::compile` returns the `Router` that `validate` already builds and discards) and build a full `RoutingState` from that router (`RoutingState::from_router`, with the forward proxies, timeout, keepalive, and filter that `from_input` sets), so rusty-conduit-switch can compile its router once per startup and per reload (P-11, Phase 3b).
- Done when: the Full verification command exits 0; `validate()` and `compile()` give identical results on every existing validation test; `from_input` is implemented through `from_router`; a divergence-ledger entry records the new API; every phase `## Verify` passes.
- Goal status: completed
- Goal status meaning: drafting | approved | executing | blocked-on-human | in-review | awaiting-acceptance | completed | abandoned
- Last completed phase: phase-0002

## Execution
- Execution mode: delegated
- Planner tier: Claude Code (Fable 5)
- Executor tier: opencode with remote-lm/ornith-1.5-35b-a3b-apex-mtp via the herdr-subagent skill (user choice 2026-11-29; agy quota exhausted)
- Full verification: cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --no-default-features --locked -- -D warnings && cargo clippy --all-targets --all-features --locked -- -D warnings && cargo test --locked && cargo test --no-default-features --locked && cargo test --all-features --locked && python3 scripts/check-pure-rust-crypto.py

## Git
- Repository: yes
- Strategy: isolated-branch
- Starting branch: main
- Work branch: goal/20261129-engine-compile-once
- Baseline commit: 05485a4c0fdd5315e4e6954a199a55d34cd17bc1
- Starting upstream at start: origin/main@05485a4c0fdd5315e4e6954a199a55d34cd17bc1
- Work upstream at start: none

## Phases
- [done] phase-0001 — RoutingInput::compile and RoutingState::from_router
- [done] phase-0002 — Divergence entry and docs

## Handoff
- Current position: completed
- Next role: planner
- Next action: none
- Last verified evidence: Gate D Full verification exit 0
- Blockers: none

## Review
- Reviewed by: Claude Code (Fable 5), planner, 2026-11-29
- Verification result: Full verification exit 0 (fmt; clippy default / no-default / all-features; tests lib 216 / 202 / 256; PURE_RUST_CRYPTO_OK)
- Diff reviewed: 05485a4..HEAD read in full (src/routing.rs, DOX.md, docs/DIVERGENCE-LEDGER.md, ledger); all paths within phase scopes
- Findings: phase-0001 test indentation misaligned (rustfmt skips long string) — fixed in phase-0002 sub-task 3; no other findings

## Log
- created ledger with 2 phases; replaces the completed ledger 20261128-engine-p09-router-index (kept in Git history)
- source: found while drafting rusty-conduit-switch Phase 3b (2026-11-29): `RoutingState::new(router, registry)` leaves `forward_proxies` empty and uses default timeout / keepalive / filter, so it cannot replace `from_input`; and `RoutingInput::validate` compiles a `Router` (via `validate_config` → `Router::from_input_with_listeners`) and throws it away
- user decisions (2026-11-29): no engine tag until every optimization is done (consumers re-pin to the new engine commit); executor order agy neon medium → claude opus medium, trying agy first
- planner decisions: additive API only (no behavior change): `compile()` runs exactly `validate()`'s steps and returns the router; `validate()` becomes `compile().map(|_| ())`; `from_input` becomes `Router::from_input` + `from_router`
- Gate A approved by the user 2026-11-29; Gates B/C: goal branch from main 05485a4, execution started
- planner rewrote phase-0001 sub-tasks with exact code blocks for a small executor model (no design change); removed the previous goal's phase-0003..0005 files
- delegated phase-0001 to opencode (ornith-1.5-35b) via herdr-subagent
- phase-0001 executed: added RoutingInput::compile (validate() = compile().map(|_| ())) and RoutingState::from_router (from_input() delegates to it); two new tests compile_matches_validate and from_router_matches_from_input; all Verify commands exit 0
- planner accepted phase-0001 (diff matches Blocks 1-4 exactly; Full verification re-run, exit 0); closed the opencode session
- phase-0002 done by planner (M-21, DOX line, test re-indent)
- Gate D passed — awaiting acceptance
- user accepted 2026-11-29; squash-merged into main (goal branch never pushed)
