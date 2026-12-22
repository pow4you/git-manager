//! Which branches the graph shows (M43): all but the hidden ones, or only the checked-out branch
//! with what it was made from and the default branch.

use std::collections::{BTreeMap, HashSet};

use super::{Options, Snapshot, fingerprint};
use crate::core::repo_ctx::RepoCtx;
use crate::services::{branches, remotes};

/// The branches "Only this branch" shows, as full ref names.
#[derive(Default, Debug)]
pub struct Near {
    /// The checked-out branch; `None` when HEAD is detached.
    pub head: Option<String>,
    /// What it was made from, nearest first: its parent branch, that one's parent, and so on.
    pub parents: Vec<String>,
    /// The local default branch.
    pub default: Option<String>,
    /// The default branch on its remote.
    pub default_remote: Option<String>,
    /// The upstreams of the local ones that have one.
    pub upstreams: BTreeMap<String, String>,
}

impl Near {
    pub fn of(ctx: &RepoCtx) -> Self {
        let head = ctx
            .try_run(&["symbolic-ref", "--quiet", "HEAD"])
            .map(|s| s.trim().to_string());
        let parents = match head.as_deref().and_then(|h| h.strip_prefix("refs/heads/")) {
            Some(branch) => branches::nesting::load(ctx).ancestors(branch),
            None => Vec::new(),
        };
        let parents = parents.iter().map(|p| format!("refs/heads/{p}")).collect();
        let default = branches::default_branch(ctx).map(|b| format!("refs/heads/{b}"));
        let mut near = Near {
            head,
            parents,
            default,
            ..Near::default()
        };
        let locals = near.locals();
        if !locals.is_empty() {
            let mut args = vec!["for-each-ref", "--format=%(refname)%1f%(upstream)"];
            args.extend(locals.iter().map(String::as_str));
            near.upstreams = ctx
                .try_run(&args)
                .unwrap_or_default()
                .lines()
                .filter_map(|l| l.split_once('\x1f'))
                // A pattern also matches the refs in a folder of that name.
                .filter(|(name, up)| !up.is_empty() && locals.iter().any(|l| l == name))
                .map(|(name, up)| (name.to_string(), up.to_string()))
                .collect();
        }
        near.default_remote = near
            .default
            .as_ref()
            .and_then(|d| near.upstreams.get(d).cloned())
            .or_else(|| remotes::head_of_main(ctx).map(|b| format!("refs/remotes/{b}")));
        near
    }

    /// The local branches, each once, the checked-out one first.
    pub fn locals(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for b in self.head.iter().chain(&self.parents).chain(&self.default) {
            if !out.contains(b) {
                out.push(b.clone());
            }
        }
        out
    }

    /// All of them.
    pub fn refs(&self) -> Vec<String> {
        let mut out = self.locals();
        out.extend(self.upstreams.values().cloned());
        out.extend(self.default_remote.clone());
        out.sort();
        out.dedup();
        out
    }
}

/// A graph that does not show every branch. Its walk starts from commits and not from ref names,
/// so it shows exactly what its snapshot saw.
pub struct Scope {
    /// The commits it starts from.
    pub from: Vec<String>,
    /// The branches that get a label, as full ref names.
    shown: HashSet<String>,
    /// The tips of the branches left out: their tags are left out with them.
    pub left_out: Vec<String>,
    /// "Only this branch": tags do not bring in other history.
    pub only: bool,
}

impl Scope {
    /// What `opts` leaves of the branches in `snap`; `None` when that is all of them.
    pub fn of(snap: &Snapshot, opts: &Options) -> Option<Scope> {
        if !opts.only && opts.hidden.is_empty() {
            return None;
        }
        let mut scope = Scope {
            from: snap.head.iter().cloned().collect(),
            shown: HashSet::new(),
            left_out: Vec::new(),
            only: opts.only,
        };
        let mut requests: Vec<&str> = Vec::new();
        for line in snap.refs.lines() {
            let f: Vec<&str> = line.split('\x1f').collect();
            if f.len() < 6 || !f[5].is_empty() || f[2].starts_with("refs/tags/") {
                continue;
            }
            let (tip, name) = (f[0], f[2]);
            if name.starts_with("refs/pull/") {
                requests.push(tip);
                continue;
            }
            let show = if opts.only {
                snap.near.iter().any(|n| n == name)
            } else {
                // The checked-out branch always shows, also when it was hidden before.
                f[4] == "*" || !opts.hidden.contains(name)
            };
            if show {
                scope.from.push(tip.to_string());
                scope.shown.insert(name.to_string());
            } else {
                scope.left_out.push(tip.to_string());
            }
        }
        if !opts.only {
            if scope.left_out.is_empty() {
                return None;
            }
            // The fetched head of a hidden branch's request would show the branch after all.
            let hidden = |tip: &&&str| !scope.left_out.iter().any(|h| h == **tip);
            let requests = requests.iter().filter(hidden).map(|t| t.to_string());
            scope.from.extend(requests.collect::<Vec<_>>());
        }
        scope.from.sort();
        scope.from.dedup();
        Some(scope)
    }

    /// Whether a ref gets a label. Tags do, wherever their commit shows.
    pub fn labels(&self, name: &str) -> bool {
        name.starts_with("refs/tags/") || self.shown.contains(name)
    }

    /// Changes when the scope does.
    pub fn fingerprint(&self) -> u64 {
        let mut shown: Vec<&String> = self.shown.iter().collect();
        shown.sort();
        fingerprint((&self.from, shown, self.only))
    }
}
