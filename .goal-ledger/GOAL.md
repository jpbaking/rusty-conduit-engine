# GOAL — Linux release binaries with a glibc 2.35 floor (F-10, workflow side)

## Goal
- Goal ID: 20261130-glibc-floor
- Outcome: The shared `cli-release.yml` builds the CLIs' Linux binaries on Ubuntu 22.04 runners and fails a release whose Linux binary needs a glibc newer than 2.35, documented in `DOX.md`.
- Done when: `.github/workflows/cli-release.yml` and `DOX.md` are byte-identical to the planner's scratch commit `d50e9ecad5af2cb066009aae303e82be5e9549bd`, and the Full verification command exits 0.
- Goal status: completed
- Goal status meaning: drafting | approved | executing | blocked-on-human | in-review | awaiting-acceptance | completed | abandoned
- Last completed phase: phase-0002

## Execution
- Execution mode: delegated
- Planner tier: Claude Fable 5 (plans, pre-verifies every phase in the scratch worktree `/tmp/rce-f10`, reviews, accepts)
- Executor tier: opencode with `remote-lm/nvidia-nemotron-3.5-bolt-74b-a9b-24gb` (Nemotron, opencode's default model) in a herdr pane
- Full verification: docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml && git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- .github DOX.md && python3 scripts/check-pure-rust-crypto.py

## Git
- Repository: yes
- Strategy: isolated-branch
- Starting branch: main
- Work branch: goal/20261130-glibc-floor
- Baseline commit: 171df61482fae07c44cd83da7b77e85bc69aaa8b
- Starting upstream at start: origin/main@171df61482fae07c44cd83da7b77e85bc69aaa8b
- Work upstream at start: none

## Phases
- [done] phase-0001 — Build Linux release binaries on ubuntu-22.04 and enforce a glibc 2.35 floor
- [done] phase-0002 — Document the glibc floor in DOX.md

## Handoff
- Current position: completed
- Next role: planner
- Next action: none
- Last verified evidence: Gate D Full verification exit 0, 2026-11-30
- Blockers: none

## Review
- Reviewed by: planner (Claude Fable 5), 2026-11-30
- Verification result: Full verification exit 0: actionlint clean, cli-release.yml and DOX.md identical to d50e9ec, PURE_RUST_CRYPTO_OK. The glibc-floor step's script was run by the planner on the 24.04-built v2.4.0 binary (fails: needs 2.39) and on an Ubuntu 22.04 build (passes: needs 2.34)
- Diff reviewed: 171df61..HEAD, read in full; 2 non-ledger paths (.github/workflows/cli-release.yml, DOX.md), both inside a phase's Scope; every commit carries the Goal-ID; no merges or foreign commits
- Findings: none. The workflow only runs on a CLI release tag, so its first real run is the next CLI release after the CLIs bump their pin

## Log
- created ledger with 2 phases. Roadmap follow-up F-10, done preventively at the user's request (2026-11-30). Measured: the released rusty-conduit-ssh v2.4.0 binary (built on ubuntu-24.04) needs GLIBC_2.39 and warns on every launch on Debian 12 and Ubuntu 22.04; the same code built on Ubuntu 22.04 needs 2.34 and runs cleanly on Debian 12. The CLIs bump their pin to this goal's merged commit in their own goals
- 2026-11-30: user approved doing F-10 preventively (glibc floor and Docker cache mounts) with Nemotron; same strategy as the previous goals: goal branch, local squash merge after a clean Gate D, no push
- delegated phase-0001 to opencode (Nemotron) in herdr, with prepared commit message files
- 2026-11-30: phase-0001 Status set to ongoing; executor begins executing phase-0001
- 2026-11-30: phase-0001 done; patch applied to .github/workflows/cli-release.yml; all sub-tasks complete; actionlint passes; diff vs scratch commit d50e9ec empty; DOX.md unchanged; awaiting planner review
- planner reviewed phase-0001: cli-release.yml identical to d50e9ec, validator clean
- delegated phase-0002 to the same opencode (Nemotron) session
- 2026-11-30: phase-0002 Status set to ongoing; executor begins executing phase-0002
- 2026-11-30: phase-0002 done; DOX.md patched with glibc 2.35 floor; all sub-tasks complete; Full verification passes (actionlint, diff vs scratch commit, crypto check); awaiting planner review
- closed phase-0002 (executor); validator clean after each phase
- planner ran Gate D: passed
- 2026-11-30: accepted under the user's up-front approval; squash-merged into main as one commit, goal branch deleted, nothing pushed
