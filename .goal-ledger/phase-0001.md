# phase-0001 — Add the reusable CLI CI and release workflows

- Status: done
- Owner: executor
- Depends on: none
- Goal: Add `.github/workflows/cli-ci.yml` and `.github/workflows/cli-release.yml` exactly as the planner pre-verified them.
- Done when: both files exist and `git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- .github/workflows/cli-ci.yml .github/workflows/cli-release.yml` exits 0.
- Pattern to follow: none (the patch is the whole change)

## Context
- The planner wrote and linted both files in a scratch worktree and saved them as `/tmp/f12-patches/engine-phase-0001.patch`. Apply that patch; do not write or edit workflow YAML by hand.
- The patch also changes `DOX.md`. That part belongs to phase-0002, so this phase applies only the two workflow paths with `--include`.
- `f73cad313c258bed0519dd94ddb36582e5c0c2e3` is the planner's scratch commit. It lives in this repository's object database (the scratch worktree shares it), so `git diff <that sha>` works here.
- Project root: `/Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine`. Your shell may start in the parent folder `rusty-conduit-series`, which has its own completed ledger that you must ignore. Start EVERY shell command with `cd /Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine && `.
- Never amend a commit. Append new lines at the END of each `## Log`.

## Scope
- In: `.github/workflows/cli-ci.yml`, `.github/workflows/cli-release.yml` (both new)
- Out: `DOX.md` (phase-0002), `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `src/`, `Cargo.toml`, `Cargo.lock`, and every other file

## Sub-tasks
1. [done] Run `git apply --include=.github/workflows/cli-ci.yml --include=.github/workflows/cli-release.yml /tmp/f12-patches/engine-phase-0001.patch` — done when: it exits 0 and `git status --porcelain -- .github` lists exactly `?? .github/workflows/cli-ci.yml` and `?? .github/workflows/cli-release.yml`.
2. [done] Run `git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- .github/workflows/cli-ci.yml .github/workflows/cli-release.yml` — done when: it exits 0 with no output.
3. [done] Run the actionlint command from `## Verify` — done when: it exits 0 with no output.

## Verify
```sh
docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml
git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- .github/workflows/cli-ci.yml .github/workflows/cli-release.yml
git diff --quiet HEAD -- DOX.md
```

## Escalate when
- `git apply` fails or reports a conflict → stop, set Status: needs-human — reason: the exact `git apply` output. Do not write the files by hand.
- actionlint reports anything → stop, set Status: needs-human — reason: the full actionlint output. Do not edit the YAML.
- `docker` is not running or cannot pull the image → stop, set Status: needs-human — reason: the docker error.

## Log
- (append-only, one line per event)
- 2026-11-30: applied patch /tmp/f12-patches/engine-phase-0001.patch with --include for cli-ci.yml and cli-release.yml only; exit 0
- 2026-11-30: git status --porcelain -- .github shows exactly ?? .github/workflows/cli-ci.yml and ?? .github/workflows/cli-release.yml
- 2026-11-30: git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- .github/workflows/cli-ci.yml .github/workflows/cli-release.yml exits 0 with no output (files match scratch commit)
- 2026-11-30: actionlint on .github/workflows/*.yml exits 0 with no output
- 2026-11-30: git diff --quiet HEAD -- DOX.md exits 0 (DOX.md unchanged, reserved for phase-0002)
- begin marker commit was skipped; recorded here instead of rewriting history

## Evidence
- (append-only: command → observed result)
- git apply --include=.github/workflows/cli-ci.yml --include=.github/workflows/cli-release.yml /tmp/f12-patches/engine-phase-0001.patch → exit 0
- git status --porcelain -- .github → ?? .github/workflows/cli-ci.yml, ?? .github/workflows/cli-release.yml
- git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- .github/workflows/cli-ci.yml .github/workflows/cli-release.yml → exit 0, no output
- docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml → exit 0, no output
- git diff --quiet HEAD -- DOX.md → exit 0 (DOX.md unchanged)
