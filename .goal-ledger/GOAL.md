# GOAL — Engine: keep the AirSwitch profile color in the importer

## Goal
- Goal ID: 20261129-engine-import-color
- Outcome: the engine's `.bak` importer keeps each FixedProfile's AirSwitch `color` on the profiles it emits (`ImportedProfile::color`), so rusty-conduit-gui can replace its own importer with the engine's without losing profile colors (M-02 consumer side, user decision 2026-11-29). TOML rendering is unchanged.
- Done when: the Full verification command exits 0; `ImportedProfile` has a `color: Option<String>` field set for the plain and the per-scheme (composite and sub-profile) cases; a divergence-ledger entry `M-22` records it; every phase `## Verify` passes.
- Goal status: completed
- Goal status meaning: drafting | approved | executing | blocked-on-human | in-review | awaiting-acceptance | completed | abandoned
- Last completed phase: phase-0002

## Execution
- Execution mode: delegated
- Planner tier: Claude Code (Fable 5)
- Executor tier: claude --model ornith --effort high via the herdr-subagent skill
- Full verification: cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --no-default-features --locked -- -D warnings && cargo clippy --all-targets --all-features --locked -- -D warnings && cargo test --locked && cargo test --no-default-features --locked && cargo test --all-features --locked && python3 scripts/check-pure-rust-crypto.py

## Git
- Repository: yes
- Strategy: isolated-branch
- Starting branch: main
- Work branch: goal/20261129-engine-import-color
- Baseline commit: c2f1f8bee08b3ee70ff144d10c3119d59c7b418b
- Starting upstream at start: origin/main@c2f1f8bee08b3ee70ff144d10c3119d59c7b418b
- Work upstream at start: none

## Phases
- [done] phase-0001 — ImportedProfile::color
- [done] phase-0002 — Divergence entry and docs

## Handoff
- Current position: completed
- Next role: planner
- Next action: none
- Last verified evidence: Gate D Full verification exit 0
- Blockers: none

## Review
- Reviewed by: planner, Claude Code, 2026-11-29
- Verification result: pass — Full verification exit 0 (clippy x3 clean; tests 234 / 219 / 275; PURE_RUST_CRYPTO_OK)
- Diff reviewed: c2f1f8b..HEAD read in full; 4 non-ledger paths, all within phase Scope: In; 5 Goal-ID commits, no merges
- Findings: none

## Log
- created ledger with 2 phases; replaces the completed ledger 20261129-engine-compile-once (kept in Git history)
- source: GUI Phase 3b survey (2026-11-29): the GUI importer keeps AirSwitch profile colors, the engine's does not (profile names are slugs in both, so only color differs); user chose "small engine addition" for parity
- planner decisions: additive field only, not rendered to TOML; every ImportedProfile emitted for a FixedProfile (plain, composite, and per-scheme sub-profiles) carries the FixedProfile's color, matching the GUI importer; the GUI goal follows on the new engine commit and the three CLIs are re-pinned to it
- user approved this goal and the GUI goal and said go (Gates A-C) on 2026-11-29; Gate B: branch goal/20261129-engine-import-color from main at baseline c2f1f8bee08b3ee70ff144d10c3119d59c7b418b
- planner pre-verified phase-0001 in a scratch worktree (257 tests with all features, new test passes, clippy clean); delegated phase-0001 to claude ornith via herdr-subagent
- phase-0001 done (2026-11-29): `ImportedProfile` gained `color: Option<String>`, set from the FixedProfile's `color` in all three `convert_fixed` literals (plain, per-scheme sub-profile, composite); `render_toml` unchanged; new test `fixed_profile_color_is_kept` passes; all Verify commands exit 0 (257 tests with all features, clippy clean across all three feature sets, fmt check clean)
- planner accepted phase-0001; began phase-0002
- Gate D passed; user's approval covered merge and push (2026-11-29); squash-merged into main (goal branch never pushed)
