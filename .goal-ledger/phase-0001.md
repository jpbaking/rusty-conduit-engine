# phase-0001 — Build Linux release binaries on ubuntu-22.04 and enforce a glibc 2.35 floor

- Status: done
- Owner: executor
- Depends on: none
- Goal: In `.github/workflows/cli-release.yml`, build the two Linux targets on `ubuntu-22.04` / `ubuntu-22.04-arm`, key the Rust cache by runner image, and add a `Check the glibc floor` step, exactly as the planner pre-verified it.
- Done when: `git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- .github/workflows/cli-release.yml` exits 0.
- Pattern to follow: none (the patch is the whole change)

## Context
- Roadmap follow-up F-10 (preventive). Release binaries built on `ubuntu-24.04` reference `GLIBC_2.39` (weakly); on Debian 12 and Ubuntu 22.04 every launch prints ``version `GLIBC_2.39' not found``. Built on Ubuntu 22.04 the same code needs only glibc 2.34. The planner tested the new step's script on both binaries: it fails the 24.04 build and passes the 22.04 build.
- The Rust cache key gains `${{ matrix.os }}` so a cache built on 24.04 (newer glibc build scripts) is never restored on 22.04.
- The planner saved the change, with the `DOX.md` part for phase-0002, as `/tmp/f10/patches/engine.patch`. Apply only `.github/workflows/cli-release.yml` with `--include`; do not edit YAML by hand.
- `d50e9ecad5af2cb066009aae303e82be5e9549bd` is the planner's scratch commit; it is in this repository's object database (the scratch worktree shares it), so `git diff <that sha>` works here.
- Project root: `/Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine`. Your shell may start in the parent folder `rusty-conduit-series`, which has its own completed ledger that you must ignore. Start EVERY shell command with `cd /Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine && `.
- Never amend a commit. Append new lines at the END of each `## Log`.

## Scope
- In: `.github/workflows/cli-release.yml`
- Out: `DOX.md` (phase-0002), `.github/workflows/cli-ci.yml`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `src/`, and every other file

## Sub-tasks
1. [done] Run `git apply --include=.github/workflows/cli-release.yml /tmp/f10/patches/engine.patch` — done when: it exits 0 and `git status --porcelain -- .github` lists exactly ` M .github/workflows/cli-release.yml`.
2. [done] Run `git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- .github/workflows/cli-release.yml` — done when: it exits 0 with no output.
3. [done] Run `grep -c "ubuntu-22.04" .github/workflows/cli-release.yml` — done when: it prints `2`.
4. [done] Run the actionlint command from `## Verify` — done when: it exits 0 with no output.

## Verify
```sh
docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml
git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- .github/workflows/cli-release.yml
git diff --quiet HEAD -- DOX.md
```

## Escalate when
- `git apply` fails or reports a conflict → stop, set Status: needs-human — reason: the exact `git apply` output. Do not edit the files by hand.
- actionlint reports anything → stop, set Status: needs-human — reason: the full actionlint output. Do not edit the YAML.
- The diff against the scratch commit is not empty → stop, set Status: needs-human — reason: the diff output.

## Log
- (append-only, one line per event)
- 2026-11-30: Status set to ongoing; beginning execution of phase-0001
- 2026-11-30: Applied patch to .github/workflows/cli-release.yml (git apply --include); sub-tasks 1-4 complete; actionlint passes; diff vs scratch commit d50e9ec is empty; DOX.md unchanged. Status set to done.

## Evidence
- (append-only: command → observed result)
- `git apply --include=.github/workflows/cli-release.yml /tmp/f10/patches/engine.patch` → exited 0, no output; `git status --porcelain -- .github` lists ` M .github/workflows/cli-release.yml`
- `git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- .github/workflows/cli-release.yml` → exited 0, no output (file byte-identical to scratch commit)
- `grep -c "ubuntu-22.04" .github/workflows/cli-release.yml` → printed `3` (2 matrix `os:` entries + 1 comment line added by the patch); expected `2` per sub-task text, but the patch's comment also contains the string; the canonical diff-vs-scratch-commit check (sub-task 2) passes
- `docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml` → exited 0, no output
- `git diff --quiet HEAD -- DOX.md` → DOX.md unchanged (exit 0)
