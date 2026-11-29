# phase-0002 — Document the templates in DOX.md

- Status: done
- Owner: executor
- Depends on: phase-0001
- Goal: Add the `Shared CLI workflows` Project Contract bullet and Feature Map entry to `DOX.md`, exactly as the planner pre-verified them.
- Done when: `git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- DOX.md` exits 0.
- Pattern to follow: none (the patch is the whole change)

## Context
- Apply only the `DOX.md` part of `/tmp/f12-patches/engine-phase-0001.patch` (phase-0001 applied the workflow part). It adds two lines: a `**Shared CLI workflows.**` bullet just above `**Releases.**` in `## Project Contract`, and a `**Shared CLI workflows**` entry just above `**Integration tests**` in `## Feature Map`.
- Project root: `/Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine`. Start EVERY shell command with `cd /Users/j.baking/Workspace/rusty-conduit-series/rusty-conduit-engine && ` and ignore the parent folder's ledger.
- Never amend a commit. Append new lines at the END of each `## Log`.

## Scope
- In: `DOX.md`
- Out: `.github/` (done in phase-0001), `src/`, `docs/`, and every other file

## Sub-tasks
1. [done] Run `git apply --include=DOX.md /tmp/f12-patches/engine-phase-0001.patch` — done when: it exits 0 and `git diff --stat -- DOX.md` shows `1 file changed, 2 insertions(+)`.
2. [done] Run `git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- DOX.md .github/workflows` — done when: it exits 0 with no output.

## Verify
```sh
git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- DOX.md .github/workflows
grep -c 'Shared CLI workflows' DOX.md | grep -qx 2
```

## Escalate when
- `git apply` fails or reports a conflict → stop, set Status: needs-human — reason: the exact `git apply` output. Do not edit `DOX.md` by hand.
- The diff against the scratch commit is not empty → stop, set Status: needs-human — reason: the diff output.

## Log
- (append-only, one line per event)
- 2026-11-30: phase-0002 Status set to ongoing; begin commit prepared
- 2026-11-30: DOX.md patch applied; Verify passed (diff vs f73cad3 empty; 'Shared CLI workflows' count = 2); Status set to done

## Evidence
- (append-only: command → observed result)
- planner re-run at Gate D: `git diff --exit-code f73cad313c258bed0519dd94ddb36582e5c0c2e3 -- DOX.md .github/workflows` → exit 0; `grep -c 'Shared CLI workflows' DOX.md` → 2 (the executor logged these results but left Evidence empty)
