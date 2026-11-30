# phase-0002 — Document the glibc floor in DOX.md

- Status: done
- Owner: executor
- Depends on: phase-0001
- Goal: Extend the `Shared CLI workflows` Project Contract bullet and Feature Map entry in `DOX.md` with the glibc 2.35 floor, exactly as the planner pre-verified them.
- Done when: `git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- DOX.md .github` exits 0.
- Pattern to follow: none (the patch is the whole change)

## Context
- Apply only the `DOX.md` part of `/tmp/f10/patches/engine.patch` (phase-0001 applied the workflow part). It changes two existing lines; it adds none.
- `d50e9ecad5af2cb066009aae303e82be5e9549bd` is the planner's scratch commit; it is in this repository's object database (the scratch worktree shares it), so `git diff <that sha>` works here.
- Project root: `/Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine`. Your shell may start in the parent folder `rusty-conduit-series`, which has its own completed ledger that you must ignore. Start EVERY shell command with `cd /Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine && `.
- Never amend a commit. Append new lines at the END of each `## Log`.

## Scope
- In: `DOX.md`
- Out: `.github/` (done in phase-0001), `src/`, `docs/`, and every other file

## Sub-tasks
1. [done] Run `git apply --include=DOX.md /tmp/f10/patches/engine.patch` — done when: it exits 0 and `git diff --stat -- DOX.md` shows `1 file changed, 2 insertions(+), 2 deletions(-)`.
2. [done] Run `git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- DOX.md .github` — done when: it exits 0 with no output.

## Verify
```sh
git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- DOX.md .github
grep -c "glibc 2.35 floor" DOX.md | grep -qx 1
```

## Escalate when
- `git apply` fails or reports a conflict → stop, set Status: needs-human — reason: the exact `git apply` output. Do not edit the files by hand.
- The diff against the scratch commit is not empty → stop, set Status: needs-human — reason: the diff output.

## Log
- (append-only, one line per event)
- 2026-11-30: Status set to ongoing; beginning execution of phase-0002
- 2026-11-30: Applied DOX.md part of patch (git apply --include=DOX.md); sub-tasks 1-2 complete; diff vs scratch commit d50e9ec empty; Full verification passes (actionlint, diff, crypto check); Status set to done.

## Evidence
- (append-only: command → observed result)
- `git apply --include=DOX.md /tmp/f10/patches/engine.patch` → exited 0, no output; `git diff --stat -- DOX.md` shows `1 file changed, 2 insertions(+), 2 deletions(-)`
- `git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- DOX.md .github` → exited 0, no output (DOX.md and .github byte-identical to scratch commit)
- `grep -c "glibc 2.35 floor" DOX.md | grep -qx 1` → exit 0 (exactly 1 line contains "glibc 2.35 floor")
- Full verification: `docker run --rm -v "$PWD:/repo" --workdir /repo rhysd/actionlint:1.7.7 -ignore 'label "windows-11-arm" is unknown' .github/workflows/*.yml && git diff --exit-code d50e9ecad5af2cb066009aae303e82be5e9549bd -- .github DOX.md && python3 scripts/check-pure-rust-crypto.py` → actionlint exit 0, diff exit 0, crypto check prints `PURE_RUST_CRYPTO_OK`
