# phase-0001 — F-06: compiled destination filter on direct dials

- Status: done
- Owner: executor
- Depends on: none
- Goal: `direct` dials answer the destination filter's domain rules from the hashed `CompiledFilter` index instead of scanning the rule lists, with identical decisions.
- Done when: `DirectDialer` stores an `Option<Arc<CompiledFilter>>`, dials through a new crate-private `connect_upstream_compiled`, the new equivalence test passes, and `## Verify` exits 0.
- Pattern to follow: `src/filter.rs:493` (`compiled_filter_agrees_with_check_host`): copy its shape (a table of filters × hosts, compare the fast path with the scanning path) for the new test.

## Context
The router already checks the filter through `CompiledFilter` (`src/filter.rs`, `DomainIndex`), but `connect_upstream_filtered` in `src/net.rs` still runs `filter.allow_rules().iter().any(|r| r.matches_domain(&domain))` (and the same for block rules) on every direct dial. Decision already made: the public API does not change. `connect_upstream_filtered(.., Option<&HostFilter>, ..)` and `DirectDialer::with_filter(Arc<HostFilter>)` keep their signatures; only the internals change. The proxy dialers (`socks5.rs`, `socks4a.rs`, `http.rs`) keep calling `connect_upstream_filtered` unchanged. No behavior or error message changes.

## Scope
- In: `src/filter.rs`, `src/net.rs`, `src/upstream/direct.rs`
- Out: `src/upstream/socks5.rs`, `src/upstream/socks4a.rs`, `src/upstream/http.rs`, `src/upstream/mod.rs`, `src/routing.rs`, all docs (phase-0007 does docs)

## Sub-tasks
1. [done] In `src/filter.rs`, add three methods to `impl CompiledFilter` (after `check_host`): `pub(crate) fn host_filter(&self) -> &HostFilter { &self.filter }`; `pub(crate) fn domain_allowed(&self, domain: &str) -> bool { self.allow.matches(domain) }`; `pub(crate) fn domain_blocked(&self, domain: &str) -> bool { self.block.matches(domain) }`. Give each a one-line doc comment; for the two `domain_*` methods say "Same answer as scanning the allow (block) rules with `FilterRule::matches_domain` for a normalized domain." — done when: `cargo check --locked` exits 0.
2. [done] In `src/net.rs`, add a crate-private `#[derive(Clone, Copy)] enum DialFilter<'a> { Scan(&'a HostFilter), Compiled(&'a CompiledFilter) }` with methods `host_filter(self) -> &'a HostFilter`, `domain_allowed(self, domain: &str) -> bool` and `domain_blocked(self, domain: &str) -> bool` (`Scan` scans `allow_rules()` / `block_rules()` with `matches_domain` exactly as the current code does; `Compiled` calls the sub-task 1 methods). Move the whole body of `connect_upstream_filtered` into a new private `async fn connect_with_filter(host: &str, port: u16, timeout: Duration, filter: Option<DialFilter<'_>>, keepalive: Option<&KeepaliveSettings>) -> io::Result<TcpStream>`. In that body, replace the two `.iter().any(|r| r.matches_domain(&domain))` computations with `f.domain_allowed(&domain)` / `f.domain_blocked(&domain)`, and every other use of the filter with `f.host_filter()` (bind it once, for example `let filter = f.host_filter();`, so the remaining lines stay unchanged). `connect_upstream_filtered` becomes a one-line wrapper passing `filter.map(DialFilter::Scan)`. Add `pub(crate) async fn connect_upstream_compiled(host: &str, port: u16, timeout: Duration, filter: Option<&CompiledFilter>, keepalive: Option<&KeepaliveSettings>) -> io::Result<TcpStream>` passing `filter.map(DialFilter::Compiled)`, with a doc comment "Like [`connect_upstream_filtered`], answering domain rules from the compiled index." — done when: `cargo test --locked net::` exits 0.
3. [done] In `src/upstream/direct.rs`, change the field to `filter: Option<Arc<CompiledFilter>>` (import `crate::filter::CompiledFilter`), make `with_filter(mut self, filter: Arc<HostFilter>)` store `Some(Arc::new(CompiledFilter::new((*filter).clone())))`, and make `connect` call `connect_upstream_compiled(&host, port, timeout, self.filter.as_deref(), self.keepalive.as_ref())`. Keep `with_filter`'s public signature and doc comment. — done when: `cargo test --locked upstream::direct` exits 0.
4. [done] In the `mod tests` of `src/net.rs`, add `#[test] fn dial_filter_compiled_agrees_with_scan()`: build `HostFilter::Allow`, `HostFilter::Block` and `HostFilter::BlockExcept` values from the rules `["example.com", "*.corp.example", "*.example.org", "10.0.0.0/8", "::1"]` (for `BlockExcept`, block = that list and allow = `["api.corp.example", "example.org"]`); for each filter and each host in `["example.com", "www.example.com", "corp.example", "a.corp.example", "b.a.corp.example", "api.corp.example", "example.org", "x.example.org", "localhost", "10.1.2.3", "EXAMPLE.com.", ""]`, compute `normalize_domain(host)` and assert that `DialFilter::Compiled(&CompiledFilter::new(f.clone()))` and `DialFilter::Scan(&f)` return the same `domain_allowed` and `domain_blocked`, with the filter mode and host in the assert message. — done when: `cargo test --locked net::tests::dial_filter_compiled_agrees_with_scan` exits 0 and reports 1 passed.
5. [done] In the `mod tests` of `src/upstream/direct.rs`, add `#[tokio::test] async fn compiled_filter_refuses_blocklisted_name_and_resolved_ip()`: bind a `tokio::net::TcpListener` on `127.0.0.1:0` that accepts in a loop; a `DirectDialer::new().with_filter(Arc::new(HostFilter::Block(vec!["localhost".parse().unwrap()])))` must fail to dial `localhost` with `crate::filter::is_access_denied(&err)`; a dialer whose filter is `HostFilter::Block` of `["127.0.0.0/8", "::1"]` must also refuse `localhost` (resolved-IP check); a dialer whose filter is `HostFilter::Block(vec!["example.invalid".parse().unwrap()])` must connect to `127.0.0.1`. — done when: `cargo test --locked upstream::direct::tests::compiled_filter_refuses_blocklisted_name_and_resolved_ip` exits 0.

6. [done] Fix-up (Gate D finding): the two comments in `compiled_filter_refuses_blocklisted_name_and_resolved_ip` claimed the accept loop makes the dial return; the TCP connect completes from the listen backlog. Reworded the first, removed the second. — done when: `! grep -q 'accept loop above' src/upstream/direct.rs` and `cargo test --locked upstream::direct` pass.
## Verify
```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --no-default-features --locked -- -D warnings
cargo test --locked
cargo test --no-default-features --locked
```

## Escalate when
- An existing test in `src/net.rs` or `src/upstream/` fails after the refactor and the failure is not a typo you introduced → stop, set Status: needs-human — reason: which test, its output, and the diff that caused it.
- Any change outside the three `In` files seems necessary (for example a caller of `connect_upstream_filtered` stops compiling) → stop, set Status: needs-human — reason: the file and compiler error.
- `DomainIndex::matches` and the scan disagree for some host in sub-task 4 → stop, set Status: needs-human — reason: the filter, host, and both answers. Do not change `DomainIndex`.

## Log
- sub-task 1 done: added `host_filter`, `domain_allowed`, `domain_blocked` to `impl CompiledFilter` in src/filter.rs after `check_host`
- sub-task 2 done: added crate-private `DialFilter` enum + `connect_upstream_compiled`; moved `connect_upstream_filtered` body into `connect_with_filter(host, port, timeout, Option<DialFilter>, keepalive)`; `connect_upstream_filtered` is now a one-line wrapper passing `DialFilter::Scan`
- sub-task 3 done: `DirectDialer.filter` is now `Option<Arc<CompiledFilter>>`; `with_filter` wraps in `CompiledFilter::new`; `connect` calls `connect_upstream_compiled`
- sub-task 4 done: added `net::tests::dial_filter_compiled_agrees_with_scan` (3 filters x 12 hosts, compiled vs scan agree on domain_allowed/domain_blocked)
- sub-task 5 done: added `upstream::direct::tests::compiled_filter_refuses_blocklisted_name_and_resolved_ip`; fixed a hang where awaiting a forever-looping accept task deadlocked — the case-C dial completes once the loop accepts
- planner review 2026-11-29: accepted. Diff 2f3403f..1229081 read in full (public API unchanged, logic identical); Verify re-run by planner: fmt, clippy x2 clean, tests 236 / 221 passed. Gate D note: the last comment in compiled_filter_refuses_blocklisted_name_and_resolved_ip says accept() lets the dial return; the TCP connect completes from the listen backlog.
- Gate D: reopened for fix-up sub-task 6 (test comment wording only) and closed again by the planner

## Evidence
- cargo check --locked → Finished dev profile (1 dead-code warning for the three new methods, expected until sub-task 2 uses them)
- cargo test --locked net:: → net::tests: ok. 13 passed; 0 failed (connect_with_filter refactor kept all existing net tests green)
- cargo test --locked upstream::direct → ok. 1 passed; 0 failed
- cargo test --locked net::tests::dial_filter_compiled_agrees_with_scan → ok. 1 passed; 0 failed
- cargo test --locked upstream::direct::tests::compiled_filter_refuses_blocklisted_name_and_resolved_ip → ok. 1 passed; 0 failed (0.01s)
