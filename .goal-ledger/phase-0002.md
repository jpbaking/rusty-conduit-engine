# phase-0002 — Divergence entry and docs

- Status: done
- Owner: planner
- Depends on: phase-0001
- Goal: Record `ImportedProfile::color` in the divergence ledger and the DOX importer contract.
- Done when: every command in `## Verify` exits 0; `docs/DIVERGENCE-LEDGER.md` has an `M-22` entry; `DOX.md`'s importer contract line mentions the color.
- Pattern to follow: `docs/DIVERGENCE-LEDGER.md` `M-21` (an additive API entry with decision `option`)

## Context
Additive, not rendered to TOML; decision `option`. Consumer: rusty-conduit-gui (its importer adapter in Phase 3b).

## Scope
- In: `docs/DIVERGENCE-LEDGER.md`, `DOX.md` (the opt-in `.bak` importer contract line)
- Out: `src/`, `Cargo.toml`, `Cargo.lock`

## Sub-tasks
1. [done] `M-22` entry naming the field, the test, and the consumer — done when: `grep -c '^| M-22' docs/DIVERGENCE-LEDGER.md` prints `1`.
2. [done] DOX importer contract line mentions that profiles carry the AirSwitch `color` (not rendered) — done when: `grep -c 'ImportedProfile::color' DOX.md` prints at least `1`.

## Verify
```sh
cargo fmt --check
cargo test --locked --all-features
git diff --exit-code HEAD -- src Cargo.toml Cargo.lock
```

## Escalate when
- (none expected; docs only)

## Log
- (append-only, one line per event)
- M-22 added; DOX importer contract mentions `ImportedProfile::color`; Verify passed (planner)

## Evidence
- (append-only: command → observed result)
- `grep -c '^| M-22' docs/DIVERGENCE-LEDGER.md` → 1; `grep -c 'ImportedProfile::color' DOX.md` → 1
- `cargo fmt --check` → exit 0; `cargo test --locked --all-features` → 275 passed; src / Cargo diff → exit 0
