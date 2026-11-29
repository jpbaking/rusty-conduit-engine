# GOAL — Shared CI and release workflow templates for the three CLIs (F-12, host side)

## Goal
- Goal ID: 20261130-cli-workflow-templates
- Outcome: The engine repository hosts `workflow_call`-only templates `.github/workflows/cli-ci.yml` and `.github/workflows/cli-release.yml` that reproduce the three CLIs' current CI and release pipelines, with the binary name as the only input, documented in `DOX.md`.
- Done when: both template files and the two `DOX.md` additions are byte-identical to the planner's pre-verified scratch commit `f73cad313c258bed0519dd94ddb36582e5c0c2e3`, and the Full verification command exits 0.
- Goal status: completed
- Goal status meaning: drafting | approved | executing | blocked-on-human | in-review | awaiting-acceptance | completed | abandoned
- Last completed phase: phase-0002

## Execution
- Execution mode: delegated
- Planner tier: Claude Fable 5 (plans, pre-verifies every phase in the scratch worktree `/tmp/rce-f12`, reviews, accepts)
- Executor tier: opencode with `remote-lm/nvidia-nemotron-3.5-bolt-74b-a9b-24gb` (Nemotron, opencode's default model) in a herdr pane
- Full verification: docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml && git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- .github/workflows DOX.md && python3 scripts/check-pure-rust-crypto.py

## Git
- Repository: yes
- Strategy: isolated-branch
- Starting branch: main
- Work branch: goal/20261130-cli-workflow-templates
- Baseline commit: 702643df652f7f6a5061c1bd1297c0a2b51ef24a
- Starting upstream at start: origin/main@702643df652f7f6a5061c1bd1297c0a2b51ef24a
- Work upstream at start: none

## Phases
- [done] phase-0001 — Add the reusable CLI CI and release workflows
- [done] phase-0002 — Document the templates in DOX.md

## Handoff
- Current position: completed
- Next role: planner
- Next action: none
- Last verified evidence: Gate D Full verification passed (actionlint clean, templates and DOX.md identical to f73cad3, PURE_RUST_CRYPTO_OK), 2026-11-30
- Blockers: none

## Review
- Reviewed by: planner (Claude Fable 5), 2026-11-30
- Verification result: Full verification exit 0 (actionlint 1.7.7 clean with the known `windows-11-arm` label ignored; `git diff --exit-code f73cad3 -- .github/workflows DOX.md` empty; PURE_RUST_CRYPTO_OK)
- Diff reviewed: 702643d..HEAD, read in full; 3 non-ledger paths (`.github/workflows/cli-ci.yml`, `.github/workflows/cli-release.yml`, `DOX.md`), all inside a phase's Scope; every commit carries the Goal-ID; no merges or foreign commits
- Findings: no code findings. Executor process issues only: phase-0001 skipped its begin marker and wrote `Status: completed` (fixed by steering), and phase-0002 left `## Evidence` empty (planner recorded the re-run). The templates only run once a CLI calls them, so their first real run is each CLI's CI after this commit is pushed

## Log
- created ledger with 2 phases. Roadmap follow-up F-12 (workspace `docs/OPTIMIZATION.md`): the three CLIs' `ci.yml` files are byte-identical and their `release.yml` files differ only in the binary name, so one pair of templates with a `binary` input replaces them. The user chose the engine as host and full-SHA pins in the CLIs (2026-11-30). The CLI callers are separate goals in each CLI repository, after this goal is merged into `main`
- 2026-11-30: user approved the plan, the goal branch, execution, and a local squash merge into main after a clean Gate D, with no push (Gates A–C)
- delegated phase-0001 to opencode (Nemotron) in herdr
- closed phase-0001 (executor)
- planner reviewed phase-0001: Verify re-run passed, workflows identical to f73cad3. The executor first skipped the begin marker and close commit and wrote `Status: completed`; fixed after one steering turn (close commit d006cc4, whose Goal-ID line is separated from the trailer block by a blank line)
- delegated phase-0002 to opencode (Nemotron) in herdr, with prepared commit message files
- 2026-11-30: phase-0002 Status set to ongoing; begin commit prepared
- closed phase-0002 (executor)
- closed phase-0002 (executor); planner ran Gate D: passed
- 2026-11-30: accepted under the user's up-front approval; squash-merged into main as one commit, goal branch deleted, nothing pushed
