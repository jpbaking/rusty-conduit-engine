# phase-0002 — Divergence entry and docs

- Status: done
- Owner: planner
- Depends on: phase-0001
- Goal: Record the new API in the divergence ledger (including that switch adopts it in Phase 3b) and the DOX Feature Map, and re-indent the new `compile_matches_validate` test that rustfmt skips.
- Done when: every command in `## Verify` exits 0; `docs/DIVERGENCE-LEDGER.md` has an `M-21` entry; `DOX.md` mentions `RoutingInput::compile` and `RoutingState::from_router`.
- Pattern to follow: `docs/DIVERGENCE-LEDGER.md` `M-20` (an additive API entry with decision `option`)

## Context
Additive API, no behavior change; decision `option` (consumers opt in). rusty-conduit-switch uses it in its Phase 3b goal for P-11.

## Scope
- In: `docs/DIVERGENCE-LEDGER.md`, `DOX.md` (Routing model Feature Map line), `src/routing.rs` (whitespace of the `compile_matches_validate` test only)
- Out: every other part of `src/`, `Cargo.toml`, `Cargo.lock`, `docs/TODO.md`

## Sub-tasks
1. [done] `M-21` entry naming both functions, their tests, and the consumer (switch, P-11) — done when: `grep -c '^| M-21' docs/DIVERGENCE-LEDGER.md` prints `1`.
2. [done] DOX Feature Map: the Routing model line mentions `RoutingInput::compile` and `RoutingState::from_router` — done when: `grep -c 'from_router' DOX.md` prints at least `1`.
3. [done] Re-indent `compile_matches_validate` in `src/routing.rs` to standard 4-space nesting (rustfmt leaves it misaligned because one string literal exceeds the line width); whitespace only — done when: `cargo fmt --check` passes and `git diff -w HEAD -- src` is empty.

## Verify
```sh
cargo fmt --check
cargo test --locked
git diff -w --exit-code 802b75c -- src Cargo.toml Cargo.lock
```

## Escalate when
- (none expected; docs only)

## Log
- (append-only, one line per event)
- planner amended before start: dropped the docs/TODO.md note (engine TODO tracks engine work; the switch adoption goes in M-21 like M-20), added sub-task 3 (whitespace fix-up found reviewing phase-0001)
- M-21 added, DOX Routing model line updated, compile_matches_validate re-indented; Verify passed

## Evidence
- (append-only: command → observed result)
- `cargo fmt --check` → exit 0
- `cargo test --locked` → exit 0 (lib 216 passed)
- `git diff -w --exit-code 802b75c -- src Cargo.toml Cargo.lock` → exit 0 (src change is whitespace only)
- `grep -c '^| M-21' docs/DIVERGENCE-LEDGER.md` → 1; `grep -c from_router DOX.md` → 1
