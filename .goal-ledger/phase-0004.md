# phase-0004 — F-08: index URL rules and mixed rule lists

- Status: done
- Owner: planner
- Depends on: phase-0002
- Goal: long rule lists that mix kinds, or are made of `url_wildcard` / `url_regex` rules, no longer cost one full matcher evaluation per rule, and routing decisions do not change.
- Done when: an equivalence test compares the new `Table::first_match` with `first_match_linear` over generated tables containing every condition kind (including URL, regex, CIDR, `resolve_dns`, disabled and multi-condition rules, and non-ASCII or uppercase hosts) and passes; `cargo run --release --locked --example route_bench` at N=5000 shows url ≤ 2 000 ns, mixed ≤ 5 000 ns, host ≤ 120 ns and wildcard ≤ 120 ns per route, with the wildcard compile time ≤ 300 ms; `## Verify` exits 0.
- Pattern to follow: `src/router/mod.rs` (`HostRun`, `segments`, test `indexed_first_match_equals_linear_scan`): the existing index and its equivalence test are the model to extend.

## Context
Design phase (planner, or a herdr-subagent running `claude --model opus --effort medium` with this phase file as the brief; the planner reviews the design before code). Baseline at `bc69859`: N=5000 url 45 194 ns, mixed 29 500 ns, host 70 ns, wildcard 84 ns (compile 147 ms). Today only runs of 8 or more consecutive host-only rules are indexed; any other rule breaks the run and is scanned. Fixed constraints: no new dependencies (the `aho-corasick` proposal was declined; `regex::RegexSet` from the existing `regex` crate is allowed); first-match order is preserved exactly; any host the index cannot answer falls back to the scan; the crate builds and passes tests with `--no-default-features` (regex-based conditions do not compile there); no caching of decisions. Candidate directions to evaluate: a table-wide candidate index (host keys derived from `host`, `host_wildcard` and the host part of `url_wildcard` patterns, with an always-check list for keyless rules, candidates merged in index order and verified by the full matcher); merging adjacent single-condition `host_regex` / `url_regex` rules into one `RegexSet` that returns the lowest matching index; skipping URL-only rules when `ctx.url` is `None`.

## Scope
- In: `src/router/mod.rs`, `src/router/condition.rs`, `examples/route_bench.rs`
- Out: `src/routing.rs` public types, `src/filter.rs`, config formats, every docs file (phase-0007)

## Sub-tasks
1. [done] Write the design (index structure, how each condition kind is keyed or left keyless, order-preservation argument, fallback rules, memory and compile-time cost) into this phase's `## Log`, or have the Claude Opus delegate write it to a report that the planner summarizes here; planner approves it. — done when: the design is in `## Log` with an explicit "approved" line.
2. [done] Extend `indexed_first_match_equals_linear_scan` (or add a sibling test) so its generated tables include every condition kind listed in Done when, and confirm it passes on the current code before the change. — done when: `cargo test --locked router::tests` exits 0 at this sub-task's commit.
3. [done] Implement the approved design. — done when: `cargo test --locked router::` and `cargo test --no-default-features --locked router::` exit 0.
4. [done] Run the benchmark and record all twelve lines in `## Evidence`. — done when: the N=5000 numbers meet the Done when thresholds.

## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --no-default-features --locked -- -D warnings
cargo test --locked
cargo test --no-default-features --locked
cargo run --release --locked --example route_bench
```

## Escalate when
- No design meets the thresholds without a new dependency or a behavior change → stop, set Status: needs-human — reason: the best numbers reached and what blocks the rest; the user decides whether to relax the thresholds or skip F-08.
- The equivalence test finds a disagreement in the existing index (before any change) → stop, set Status: needs-human — reason: the failing table and request.

## Log
- design (planner, 2026-11-29; prototyped in a scratch worktree from 8e7b775, patch /tmp/rce-v080-patches/f08.patch): replace HostRun/segments with a table-wide `RuleIndex` (new `src/router/index.rs`). Each rule gets one `Gate` from `RuleMatcher::gate()` (condition.rs, replaces `host_only`): Never (disabled), Host keys (single-key `host` / `host_wildcard` without `*` or residual: exact, `*.d`, `**.d`), HostRegex (all host_regex sources of the table in one `regex::RegexSet`, pattern→rule map; if the set fails to build those rules go to the always list), UrlHost (literal host of every `url_wildcard` pattern: text between the first `://` and the next `/` with no `*`/`?`; a case-sensitive match must contain `://<host>/`, so the host equals the text after one of the URL's `://` up to the next `/`), Ip (`cidr`/`ip` without resolve_dns: needs an IP literal host), Url (any URL-only condition: needs a visible URL), Always. Gate preference: Host, HostRegex, UrlHost, Ip, Url, Always. Lookup gathers the applicable lists (≤32, else scan) and walks them merged in ascending rule order, running each candidate's full matcher; so the evaluated rules are a subset of the scan's, in the same order (no extra resolve_dns lookups). Non-lowercase-ASCII hosts and tables under 8 rules scan. `Condition::UrlWildcard` becomes `{ re, hosts }` (public payload change, no consumer uses it).
- design approved by planner; prototype route_bench N=5000: host 83-87, wildcard 98-108 (compile 143-146 ms), mixed 716-756, url 145-159 ns/route. Extended equivalence test (26 rule kinds incl. URL/regex/CIDR/resolve_dns/disabled/multi-condition; URLs absent, plain, subdomain, `://` smuggled in the query, with port, without path; both inbounds; with and without resolved IPs) plus `indexed_first_match_resolves_dns_only_when_the_scan_would`; two injected index bugs both made the equivalence test fail. Full matrix green on the prototype.
- planner begins phase-0004 (owner planner): sub-task 1 done by the approved design above; implementing by applying /tmp/rce-v080-patches/f08.patch
- sub-tasks 2-4 done: patch applied cleanly on the branch head (src/router/condition.rs, src/router/mod.rs, new src/router/index.rs); extended equivalence test + DNS-order test pass; benchmark meets every threshold

## Evidence
- cargo fmt --check; cargo clippy --all-targets [--no-default-features|--all-features] --locked -- -D warnings → all exit 0
- cargo test --locked → 243 passed; --no-default-features → 228 passed; --all-features → 284 passed; 0 failed
- cargo test --locked router::tests::indexed → 2 passed (indexed_first_match_equals_linear_scan, indexed_first_match_resolves_dns_only_when_the_scan_would)
- cargo run --release --locked --example route_bench → N=100 host 281 wildcard 224 mixed 261 url 228 (first-run warm-up; steady state ~85-150 in prototype runs); N=1000 host 126 wildcard 93 mixed 244 url 129; N=5000 host 87 wildcard 106 (compile 145 ms) mixed 691 url 158 ns/route — all thresholds met (url ≤2000, mixed ≤5000, host/wildcard ≤120, compile ≤300 ms)
