//! Table-wide first-match index.
//!
//! Every rule is filed under its [`Gate`]: host keys, host regexes (one `RegexSet` per
//! table), URL host keys, "IP literal only", "visible URL only", or the always-checked list.
//! A lookup gathers the lists that can hold a match for the request and walks them merged
//! in ascending rule order, running each candidate's full matcher. The first candidate that
//! matches is the linear scan's first match: every rule that can match the request is on
//! one of the gathered lists (each gate is a necessary condition of its rule), and
//! candidates are tried in rule order, so the rules evaluated are a subset of those the scan
//! evaluates before its match, in the same order (a `resolve_dns` lookup is never triggered
//! earlier than the scan would trigger it).

use std::collections::HashMap;

use super::condition::{Gate, MatchContext, RuleMatcher};

/// Most lists one lookup can merge; a request needing more falls back to the scan.
const MAX_LISTS: usize = 32;

/// Rule indices (ascending, no duplicates) per key.
#[derive(Debug, Clone, Default)]
struct Keyed(HashMap<Box<str>, Vec<u32>>);

impl Keyed {
    fn add(&mut self, key: &str, rule: u32) {
        let list = self.0.entry(key.into()).or_default();
        if list.last() != Some(&rule) {
            list.push(rule);
        }
    }

    fn get(&self, key: &str) -> Option<&[u32]> {
        if self.0.is_empty() {
            return None;
        }
        self.0.get(key).map(Vec::as_slice)
    }
}

/// The `host_regex` gates of one table as one set; `rules[p]` is the rule of pattern `p`.
#[cfg(feature = "routing")]
#[derive(Debug, Clone)]
struct HostRegexSet {
    set: regex::RegexSet,
    rules: Vec<u32>,
}

/// The index of one table (see the module docs).
#[derive(Debug, Clone, Default)]
pub(super) struct RuleIndex {
    exact: Keyed,
    apex_and_subdomains: Keyed,
    subdomains: Keyed,
    has_suffix_keys: bool,
    #[cfg(feature = "routing")]
    host_regex: Option<HostRegexSet>,
    url_host: Keyed,
    ip: Vec<u32>,
    url: Vec<u32>,
    always: Vec<u32>,
}

impl RuleIndex {
    pub(super) fn new<'a>(matchers: impl IntoIterator<Item = &'a RuleMatcher>) -> Self {
        let mut index = Self::default();
        #[cfg(feature = "routing")]
        let mut host_regex: (Vec<&str>, Vec<u32>) = (Vec::new(), Vec::new());
        for (i, m) in matchers.into_iter().enumerate() {
            let i = u32::try_from(i).expect("rule count fits in u32");
            match m.gate() {
                Gate::Never => {}
                Gate::Host {
                    exact,
                    apex_and_subdomains,
                    subdomains,
                } => {
                    for k in exact {
                        index.exact.add(k, i);
                    }
                    for k in apex_and_subdomains {
                        index.apex_and_subdomains.add(k, i);
                    }
                    for k in subdomains {
                        index.subdomains.add(k, i);
                    }
                }
                #[cfg(feature = "routing")]
                Gate::HostRegex(res) => {
                    for re in res {
                        host_regex.0.push(re.as_str());
                        host_regex.1.push(i);
                    }
                }
                #[cfg(not(feature = "routing"))]
                Gate::HostRegex(_) => index.always.push(i),
                Gate::UrlHost(hosts) => {
                    for k in hosts {
                        index.url_host.add(k, i);
                    }
                }
                Gate::Ip => index.ip.push(i),
                Gate::Url => index.url.push(i),
                Gate::Always => index.always.push(i),
            }
        }
        #[cfg(feature = "routing")]
        if !host_regex.1.is_empty() {
            // The patterns are those of already-built regexes with default options, so the
            // set agrees with them; if it cannot be built (size limit), check those rules
            // one by one instead.
            match regex::RegexSet::new(&host_regex.0) {
                Ok(set) => {
                    index.host_regex = Some(HostRegexSet {
                        set,
                        rules: host_regex.1,
                    })
                }
                Err(_) => {
                    index.always.extend(host_regex.1);
                    index.always.sort_unstable();
                    index.always.dedup();
                }
            }
        }
        index.has_suffix_keys =
            !index.apex_and_subdomains.0.is_empty() || !index.subdomains.0.is_empty();
        index
    }

    /// The first rule that matches, or `Err(())` when this request needs the linear scan
    /// (a host that is not lowercase ASCII, or more candidate lists than [`MAX_LISTS`]).
    pub(super) fn first_match(
        &self,
        ctx: &MatchContext<'_>,
        matches: impl Fn(usize) -> bool,
    ) -> Result<Option<usize>, ()> {
        let host = ctx.host;
        if !host.is_ascii() || host.bytes().any(|b| b.is_ascii_uppercase()) {
            return Err(());
        }
        #[cfg(feature = "routing")]
        let regex_hits: Vec<u32> = match &self.host_regex {
            Some(h) => {
                let mut hits: Vec<u32> = h.set.matches(host).iter().map(|p| h.rules[p]).collect();
                hits.dedup();
                hits
            }
            None => Vec::new(),
        };
        let mut lists: [&[u32]; MAX_LISTS] = [&[]; MAX_LISTS];
        let mut n = 0;
        push(&mut lists, &mut n, Some(&self.always))?;
        #[cfg(feature = "routing")]
        push(&mut lists, &mut n, Some(&regex_hits))?;
        push(&mut lists, &mut n, self.exact.get(host))?;
        push(&mut lists, &mut n, self.apex_and_subdomains.get(host))?;
        if self.has_suffix_keys {
            for (i, b) in host.bytes().enumerate() {
                if b == b'.' {
                    let suffix = &host[i + 1..];
                    push(&mut lists, &mut n, self.apex_and_subdomains.get(suffix))?;
                    push(&mut lists, &mut n, self.subdomains.get(suffix))?;
                }
            }
        }
        if ctx.ip.is_some() {
            push(&mut lists, &mut n, Some(&self.ip))?;
        }
        if let Some(url) = ctx.url {
            push(&mut lists, &mut n, Some(&self.url))?;
            if !self.url_host.0.is_empty() {
                for (p, _) in url.match_indices("://") {
                    let start = p + 3;
                    let end = url[start..].find('/').map_or(url.len(), |e| start + e);
                    push(&mut lists, &mut n, self.url_host.get(&url[start..end]))?;
                }
            }
        }
        Ok(merged_first(&mut lists[..n], matches))
    }
}

/// Add a non-empty `list` to `lists[..n]`, or fail when `lists` is full.
fn push<'l>(
    lists: &mut [&'l [u32]; MAX_LISTS],
    n: &mut usize,
    list: Option<&'l [u32]>,
) -> Result<(), ()> {
    match list {
        Some(l) if !l.is_empty() => {
            *lists.get_mut(*n).ok_or(())? = l;
            *n += 1;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Walk `lists` (each ascending) merged in ascending order, without repeats, and return the
/// first index for which `matches` holds.
fn merged_first(lists: &mut [&[u32]], matches: impl Fn(usize) -> bool) -> Option<usize> {
    if let [only] = lists {
        return only.iter().map(|&i| i as usize).find(|&i| matches(i));
    }
    loop {
        let next = lists.iter().filter_map(|l| l.first()).min().copied()?;
        for l in lists.iter_mut() {
            if l.first() == Some(&next) {
                *l = &l[1..];
            }
        }
        if matches(next as usize) {
            return Some(next as usize);
        }
    }
}
