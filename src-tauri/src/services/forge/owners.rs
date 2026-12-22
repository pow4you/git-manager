//! Who CODEOWNERS names for the files a branch changes: the reviewers Create pull request
//! suggests.
//!
//! The file is read from the branch the request goes into, as the forges do, and only from
//! commits, so it costs no request. As in `.gitignore`, the last rule that matches a file counts;
//! on GitLab that holds per section (`[Name]`), and a rule without owners takes its section's.

use std::collections::BTreeMap;
use std::path::Path;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Serialize;

use super::{ForgeRepo, Kind, auth, authors};
use crate::core::repo_ctx::RepoCtx;

/// Someone who can be asked to review a request.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reviewer {
    /// The login, or `organization/team`.
    pub name: String,
    /// A GitHub team rather than a person.
    pub team: bool,
    /// How many of the changed files they own.
    pub files: usize,
}

/// Where the forge looks for the file; the first one found counts.
fn places(kind: Kind) -> [&'static str; 3] {
    match kind {
        Kind::Github => [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"],
        Kind::Gitlab => ["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"],
    }
}

/// One line of the file.
struct Rule {
    /// The section it is in; 0 before the first and on GitHub.
    section: usize,
    /// What it matches; None for a pattern that cannot be read.
    pattern: Option<Gitignore>,
    /// `folder/*` means the files right in the folder, not those deeper down.
    direct: bool,
    /// Its owners as written.
    owners: Vec<String>,
}

impl Rule {
    fn matches(&self, file: &str) -> bool {
        let Some(p) = &self.pattern else { return false };
        let path = Path::new(file);
        if self.direct {
            p.matched(path, false).is_ignore()
        } else {
            p.matched_path_or_any_parents(path, false).is_ignore()
        }
    }
}

/// The words of a line up to a `#`; `\ ` is a space inside a word and stays escaped.
fn words(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let (mut word, mut escaped) = (String::new(), false);
    for c in line.chars() {
        if escaped || !c.is_whitespace() {
            escaped = c == '\\' && !escaped;
            word.push(c);
        } else if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    let comment = out.iter().position(|w| w.starts_with('#')).unwrap_or(out.len());
    out.truncate(comment);
    out
}

/// The owners after a GitLab section's `[Name]` or `^[Name][2]`; None for any other line.
fn section_owners(line: &str) -> Option<Vec<String>> {
    let rest = line.trim_start_matches('^').strip_prefix('[')?;
    let (_, mut rest) = rest.split_once(']')?;
    if let Some((_, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        rest = after;
    }
    Some(words(rest))
}

fn parse(kind: Kind, text: &str) -> Vec<Rule> {
    let mut rules = Vec::new();
    let (mut section, mut defaults) = (0, Vec::new());
    for line in text.lines().map(str::trim) {
        if kind == Kind::Gitlab
            && let Some(owners) = section_owners(line)
        {
            section += 1;
            defaults = owners;
            continue;
        }
        let mut words = words(line).into_iter();
        let Some(written) = words.next() else { continue };
        // GitLab finds a path without a leading slash in any folder.
        let pattern = if kind == Kind::Gitlab && !written.starts_with(['/', '*', '!']) {
            format!("**/{written}")
        } else {
            written
        };
        let owners: Vec<String> = words.collect();
        let mut one = GitignoreBuilder::new("");
        rules.push(Rule {
            section,
            direct: pattern.ends_with("/*"),
            pattern: one.add_line(None, &pattern).ok().and_then(|b| b.build().ok()),
            owners: if owners.is_empty() { defaults.clone() } else { owners },
        });
    }
    rules
}

/// Owners as written in the file, with how many of `files` each owns, most first.
fn owners_of(kind: Kind, text: &str, files: &[&str]) -> Vec<(String, usize)> {
    let rules = parse(kind, text);
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for file in files {
        let mut last: BTreeMap<usize, &Rule> = BTreeMap::new();
        for r in rules.iter().filter(|r| r.matches(file)) {
            last.insert(r.section, r);
        }
        let mut owners: Vec<&str> = last.values().flat_map(|r| &r.owners).map(String::as_str).collect();
        owners.sort_unstable();
        owners.dedup();
        for o in owners {
            *count.entry(o).or_default() += 1;
        }
    }
    let mut out: Vec<(String, usize)> = count.into_iter().map(|(o, n)| (o.to_string(), n)).collect();
    out.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    out
}

/// The account or team an owner stands for. An address counts only when it names the login itself;
/// GitLab groups and roles (`@@maintainers`) cannot be asked for a review.
fn reviewer(fr: &ForgeRepo, owner: &str, files: usize) -> Option<Reviewer> {
    let name = match owner.strip_prefix('@') {
        Some(name) => name.to_string(),
        None => authors::noreply_author(owner, Some(fr)).filter(|a| a.host == fr.host)?.login,
    };
    let team = name.contains('/');
    let known = !name.is_empty() && !name.starts_with('@') && !(team && fr.kind == Kind::Gitlab);
    known.then_some(Reviewer { name, team, files })
}

/// Who could review what `head` changes since it left `base`, those with the most files first.
/// The repository's own login is left out. Empty without a CODEOWNERS file.
pub fn suggest(ctx: &RepoCtx, fr: &ForgeRepo, base: &str, head: &str) -> Vec<Reviewer> {
    let text = places(fr.kind)
        .iter()
        .find_map(|place| ctx.try_run(&["show", &format!("{base}:{place}")]));
    let Some(text) = text else { return Vec::new() };
    let range = format!("{base}...{head}");
    let changed = ctx
        .try_run(&["diff", "--name-only", "--no-renames", "-z", &range])
        .unwrap_or_default();
    let files: Vec<&str> = changed.split('\0').filter(|f| !f.is_empty()).collect();
    let me = auth::login_of(ctx, &fr.host()).unwrap_or_default();
    owners_of(fr.kind, &text, &files)
        .into_iter()
        .filter_map(|(owner, n)| reviewer(fr, &owner, n))
        .filter(|r| !r.name.eq_ignore_ascii_case(&me))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owners(kind: Kind, text: &str, files: &[&str]) -> Vec<(String, usize)> {
        owners_of(kind, text, files)
    }

    fn one(kind: Kind, text: &str, file: &str) -> String {
        let found: Vec<String> = owners(kind, text, &[file]).into_iter().map(|(o, _)| o).collect();
        found.join(" ")
    }

    /// The rules of GitHub's own example file.
    #[test]
    fn the_last_matching_rule_counts() {
        let text = "# comment\n*       @global1 @global2\n*.js    @js-owner #inline comment\n/build/logs/ @doctocat\n\
                    docs/*  docs@example.com\napps/ @octocat\n/docs/ @doctocat\n/scripts/ @doctocat @octocat\n\
                    **/logs @octocat\n/apps/ @octocat\n/apps/github\nwith\\ space/ @spacy\n";
        let of = |f: &str| one(Kind::Github, text, f);
        assert_eq!(of("README.md"), "@global1 @global2");
        assert_eq!(of("src/deep/a.js"), "@js-owner");
        assert_eq!(of("build/logs/x/y.txt"), "@octocat");
        assert_eq!(of("docs/sub/a.md"), "@doctocat");
        assert_eq!(of("scripts/a.sh"), "@doctocat @octocat");
        assert_eq!(of("apps/web/a.ts"), "@octocat");
        assert_eq!(of("apps/github/a.ts"), "", "a rule without owners takes them away");
        assert_eq!(of("with space/a.ts"), "@spacy");
        // `docs/*` is the files right in docs.
        assert_eq!(one(Kind::Github, "docs/* @d", "docs/a.md"), "@d");
        assert_eq!(one(Kind::Github, "docs/* @d", "docs/sub/a.md"), "");
        assert_eq!(one(Kind::Github, "/a/b @d", "x/a/b"), "");
    }

    #[test]
    fn gitlab_sections_each_have_their_owner() {
        let text = "* @all\n[Docs] @writer\ndocs/\n*.md @md\n^[Backend][2] @back\n*.rs\nconfig/ @ops\n";
        let of = |f: &str| one(Kind::Gitlab, text, f);
        assert_eq!(of("a.txt"), "@all");
        assert_eq!(of("docs/a.txt"), "@all @writer");
        assert_eq!(of("docs/a.md"), "@all @md");
        assert_eq!(of("src/a.rs"), "@all @back");
        assert_eq!(of("deep/config/a.rs"), "@all @ops");
        assert_eq!(one(Kind::Github, "[Docs] @writer\n", "a.txt"), "");
    }

    #[test]
    fn owners_become_reviewers() {
        assert_eq!(
            owners(Kind::Github, "* @a\n*.rs @a @org/core\n", &["x.rs", "y.rs", "z.md"]),
            [("@a".to_string(), 3), ("@org/core".to_string(), 2)]
        );
        let repo = |kind, host: &str| ForgeRepo {
            kind,
            host: host.into(),
            owner: "o".into(),
            name: "n".into(),
            remote: "origin".into(),
            web_url: String::new(),
        };
        let gh = repo(Kind::Github, "github.com");
        let named = |fr: &ForgeRepo, o: &str| reviewer(fr, o, 1).map(|r| (r.name, r.team));
        assert_eq!(named(&gh, "@lea"), Some(("lea".into(), false)));
        assert_eq!(named(&gh, "@org/core"), Some(("org/core".into(), true)));
        assert_eq!(named(&gh, "3+lea@users.noreply.github.com"), Some(("lea".into(), false)));
        assert_eq!(named(&gh, "docs@example.com"), None);
        let gl = repo(Kind::Gitlab, "gitlab.com");
        assert_eq!(named(&gl, "@lea"), Some(("lea".into(), false)));
        assert_eq!(named(&gl, "@group/sub"), None);
        assert_eq!(named(&gl, "@@maintainers"), None);
    }
}
