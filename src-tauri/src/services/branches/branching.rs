//! Branching rules per repository (M16): a default branch chosen by hand, the naming rule for new
//! branches and the layout of the long-lived branches.
//!
//! The rules are stored in the settings. Once the settings are loaded they are installed here, so
//! every part of the backend that asks for the default branch or names a branch sees them. The
//! layout itself is resolved in the frontend, which knows the local date for period branches.
//! GitHub's default branch is remembered here when the GitHub status loads.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::core::repo_ctx::RepoCtx;

/// Branch name pattern when none is set.
pub const DEFAULT_PATTERN: &str = "{type}/{name}";
/// Words kept in `{name}` when none is set.
pub const DEFAULT_WORDS: u32 = 4;
/// The most words `{name}` may keep.
pub const MAX_WORDS: u32 = 8;

/// One repository's branching rules: default branch, naming and layout.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RepoBranching {
    /// Default branch chosen by hand; empty means detect it.
    pub default_branch: String,
    /// New branch names: `{type}` and `{name}` are filled in. Empty means `{type}/{name}`.
    pub pattern: String,
    /// Words kept in `{name}`; 0 means 4.
    pub words: u32,
    /// The long-lived branches.
    pub layout: Layout,
}

impl RepoBranching {
    /// Whether everything is left at its default (such entries are not saved).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The long-lived branches of a repository. Which fields count depends on `kind`; presets fill
/// them in the settings.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// Empty (no layout: nothing is protected), `simple`, `environments`, `timeboxed` or `custom`.
    pub kind: String,
    /// Where feature branches merge; empty means the default branch.
    pub integration: String,
    /// Environments: the testing and production branches, e.g. `testing` and `deploy/prod`.
    pub testing: String,
    /// Environments: the production branch, e.g. `deploy/prod`.
    pub production: String,
    /// Time-boxed: `day`, `week` or `sprint`.
    pub period: String,
    /// Sprint length in days, and the first day of sprint 1 (`YYYY-MM-DD`).
    pub sprint_days: u32,
    /// Time-boxed sprints: the first day of sprint 1 (`YYYY-MM-DD`).
    pub sprint_start: String,
}

/// Valid values of [`Layout::kind`].
pub const KINDS: &[&str] = &["", "simple", "environments", "timeboxed", "custom"];
/// Valid values of [`Layout::period`].
pub const PERIODS: &[&str] = &["", "day", "week", "sprint"];

/// Why the rules cannot be saved, if they cannot.
pub fn problem(b: &RepoBranching) -> Option<String> {
    let pattern = b.pattern.trim();
    if !pattern.is_empty() && !pattern.contains("{name}") {
        return Some("The branch name pattern needs {name}.".into());
    }
    if pattern.contains(char::is_whitespace) {
        return Some("The branch name pattern cannot contain spaces.".into());
    }
    if b.words > MAX_WORDS {
        return Some(format!("A branch name keeps 1 to {MAX_WORDS} words."));
    }
    let l = &b.layout;
    if !KINDS.contains(&l.kind.as_str()) {
        return Some(format!("Unknown branch layout \"{}\".", l.kind));
    }
    if !PERIODS.contains(&l.period.as_str()) {
        return Some(format!("Unknown period \"{}\".", l.period));
    }
    for (what, name) in [
        ("default branch", &b.default_branch),
        ("integration branch", &l.integration),
        ("testing branch", &l.testing),
        ("production branch", &l.production),
    ] {
        if name.contains(char::is_whitespace) || name.starts_with('-') {
            return Some(format!("The {what} name is not a valid branch name."));
        }
    }
    if l.period == "sprint" {
        if !(l.sprint_days == 0 || (1..=90).contains(&l.sprint_days)) {
            return Some("A sprint lasts 1 to 90 days.".into());
        }
        if !l.sprint_start.is_empty() && !is_date(&l.sprint_start) {
            return Some("The first sprint day must be a date like 2026-01-05.".into());
        }
    }
    None
}

/// Whether `s` looks like `YYYY-MM-DD`.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && s.chars()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

// ---------------------------------------------------------------------------------------------
// Installed rules and remembered GitHub defaults

/// The map key of a repository path: forward slashes, no trailing slash, lower case on
/// Windows.
fn key(repo: &str) -> String {
    let p = repo.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) { p.to_lowercase() } else { p }
}

/// What the app knows about each repository's branches, by [`key`]; shared by every context.
#[derive(Default)]
struct Known {
    /// The rules, from the settings.
    rules: Mutex<HashMap<String, RepoBranching>>,
    /// Default branches reported by GitHub this session.
    github_defaults: Mutex<HashMap<String, String>>,
}

impl Known {
    fn rules(&self) -> MutexGuard<'_, HashMap<String, RepoBranching>> {
        self.rules.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn github_defaults(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.github_defaults.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Use these rules from now on, in every context that shares state with `ctx` (called whenever
/// the settings are loaded or saved).
pub fn install(ctx: &RepoCtx, rules: &BTreeMap<String, RepoBranching>) {
    let map = rules.iter().map(|(k, v)| (key(k), v.clone())).collect();
    *ctx.shared::<Known>().rules() = map;
}

/// Set the rules of one repository (tests).
#[cfg(test)]
pub fn install_for(ctx: &RepoCtx, rules: RepoBranching) {
    ctx.shared::<Known>().rules().insert(key(&ctx.path().to_string_lossy()), rules);
}

/// The rules of a repository; defaults when it has none.
pub fn rules_for(ctx: &RepoCtx) -> RepoBranching {
    let known = ctx.shared::<Known>();
    let rules = known.rules();
    rules.get(&key(&ctx.path().to_string_lossy())).cloned().unwrap_or_default()
}

/// Remember the default branch GitHub reports for a repository.
pub fn remember_github_default(ctx: &RepoCtx, branch: &str) {
    ctx.shared::<Known>()
        .github_defaults()
        .insert(key(&ctx.path().to_string_lossy()), branch.to_string());
}

/// The default branch GitHub reported for a repository this session, if any.
pub fn github_default(ctx: &RepoCtx) -> Option<String> {
    let known = ctx.shared::<Known>();
    let defaults = known.github_defaults();
    defaults.get(&key(&ctx.path().to_string_lossy())).cloned()
}

// ---------------------------------------------------------------------------------------------
// Naming

/// Leading verbs dropped when a subject becomes a branch name.
const VERBS: &[&str] = &[
    "add",
    "adds",
    "added",
    "update",
    "updates",
    "updated",
    "fix",
    "fixes",
    "fixed",
    "remove",
    "removes",
    "removed",
    "refactor",
    "use",
    "make",
    "implement",
    "improve",
    "change",
    "rename",
    "move",
    "support",
    "allow",
    "create",
    "delete",
    "clean",
    "tidy",
    "introduce",
    "format",
    "test",
    "bump",
    "upgrade",
    "extract",
    "drop",
    "document",
    "describe",
    "explain",
    "detect",
    "show",
    "offer",
    "keep",
    "let",
    "mock",
];
/// Small words left out of branch names.
const STOP: &[&str] = &[
    "a", "an", "the", "to", "of", "for", "and", "in", "on", "with", "from", "into",
];

/// File extensions dropped from file names in a subject (`search.ts` becomes `search`); the same
/// words on their own stay (`Update vue to 3.5.13`).
const EXTENSIONS: &[&str] = &[
    "ts", "tsx", "js", "jsx", "mjs", "rs", "vue", "py", "css", "scss", "html", "md", "json",
    "toml", "yml", "yaml", "lock",
];

/// The subject with the extension of every file name in it removed.
fn without_extensions(subject: &str) -> String {
    subject
        .split(' ')
        .map(|token| match token.rsplit_once('.') {
            Some((stem, ext))
                if !stem.is_empty()
                    && !stem.ends_with(|c: char| c.is_ascii_digit())
                    && EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) =>
            {
                stem
            }
            _ => token,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The type of a conventional prefix (`feat:`, `fix(ui):`, `chore!:`), and the subject without it.
fn conventional(subject: &str) -> (Option<&'static str>, &str) {
    if let Some((head, rest)) = subject.split_once(':') {
        let word = head
            .split(['(', '!'])
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let t = match word.as_str() {
            "feat" | "feature" => Some("feat"),
            "fix" | "bugfix" | "hotfix" => Some("fix"),
            "docs" | "doc" => Some("docs"),
            "test" | "tests" => Some("test"),
            "refactor" | "perf" | "style" => Some("refactor"),
            "chore" | "build" | "ci" | "deps" => Some("chore"),
            _ => None,
        };
        if t.is_some() {
            return (t, rest.trim());
        }
    }
    (None, subject.trim())
}

/// The kind of change a commit subject describes: feat, fix, docs, test, refactor or chore.
pub fn change_type(subject: &str) -> &'static str {
    let (prefixed, rest) = conventional(subject);
    if let Some(t) = prefixed {
        return t;
    }
    let lower = rest.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '.')
        .filter(|w| !w.is_empty())
        .collect();
    let first = words.first().copied().unwrap_or("");
    match first {
        "fix" | "fixes" | "fixed" | "repair" | "correct" => return "fix",
        "test" | "tests" | "cover" => return "test",
        "doc" | "docs" | "document" => return "docs",
        "bump" | "upgrade" | "downgrade" | "pin" => return "chore",
        "refactor" | "rename" | "move" | "extract" | "format" | "clean" | "tidy" | "simplify"
        | "inline" | "remove" | "delete" | "drop" => {
            // "Remove the old README" is still documentation.
            if !words.iter().any(|w| is_docs_word(w)) {
                return "refactor";
            }
        }
        _ => {}
    }
    if words.iter().any(|w| is_docs_word(w)) || lower.contains("comments") {
        return "docs";
    }
    if words
        .iter()
        .any(|w| matches!(*w, "dependency" | "dependencies" | "deps" | "lockfile"))
    {
        return "chore";
    }
    // "Update vue to 3.5.13": a version bump.
    if let Some(i) = words.iter().position(|w| *w == "to")
        && words
            .get(i + 1)
            .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()))
    {
        return "chore";
    }
    if words
        .iter()
        .any(|w| matches!(*w, "test" | "tests" | "spec"))
    {
        return "test";
    }
    "feat"
}

/// Whether a word names documentation (README, CHANGELOG, a `.md` file).
fn is_docs_word(w: &str) -> bool {
    w == "readme"
        || w == "changelog"
        || w == "docs"
        || w == "documentation"
        || w.ends_with(".md")
        || w == "readme.md"
}

/// Words of a subject for a branch name: a leading verb and filler words dropped, camelCase split,
/// at most `words` of them. "Add highlightMatch to search.ts" gives `highlight-match-search`.
pub fn name_words(subject: &str, words: usize) -> String {
    let (_, subject) = conventional(subject);
    // "(4 files)" and the like say nothing about the change.
    let subject = match subject.rfind(" (") {
        Some(i) if subject.trim_end().ends_with(')') => &subject[..i],
        _ => subject,
    };
    let subject = without_extensions(subject);
    let mut spaced = String::new();
    let mut prev_lower = false;
    for c in subject.chars() {
        if c.is_uppercase() && prev_lower {
            spaced.push(' ');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        spaced.push(c);
    }
    let all: Vec<String> = spaced
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    let skip = usize::from(all.first().is_some_and(|w| VERBS.contains(&w.as_str())));
    let mut kept: Vec<&str> = Vec::new();
    for w in all.iter().skip(skip).map(String::as_str) {
        if !STOP.contains(&w) && !kept.contains(&w) && kept.len() < words.max(1) {
            kept.push(w);
        }
    }
    if kept.is_empty() {
        "branch".into()
    } else {
        kept.join("-")
    }
}

/// A branch name for a commit subject by a pattern such as `{type}/{name}` or `lea/{name}`.
pub fn apply(pattern: &str, words: u32, subject: &str) -> String {
    let pattern = match pattern.trim() {
        "" => DEFAULT_PATTERN,
        p => p,
    };
    let words = if words == 0 {
        DEFAULT_WORDS
    } else {
        words.min(MAX_WORDS)
    };
    let raw = pattern
        .replace("{type}", change_type(subject))
        .replace("{name}", &name_words(subject, words as usize));
    let parts: Vec<String> = raw
        .split('/')
        .map(|p| {
            p.trim()
                .replace(char::is_whitespace, "-")
                .trim_matches(|c| c == '-' || c == '.')
                .to_string()
        })
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        "branch".into()
    } else {
        parts.join("/")
    }
}

/// The name a new branch for this subject gets in this repository.
pub fn name_for(ctx: &RepoCtx, subject: &str) -> String {
    let r = rules_for(ctx);
    apply(&r.pattern, r.words, subject)
}

/// `name`, or `name-2`, `name-3` ... when a local branch already has it (case-insensitively, as
/// loose refs collide on Windows and macOS).
pub fn unique(ctx: &RepoCtx, name: &str) -> String {
    let taken: HashSet<String> = ctx.try_run(
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )
    .unwrap_or_default()
    .lines()
    .map(str::to_lowercase)
    .collect();
    let mut candidate = name.to_string();
    let mut n = 2;
    while taken.contains(&candidate.to_lowercase()) {
        candidate = format!("{name}-{n}");
        n += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_types_from_subjects() {
        let cases = [
            ("Add highlightMatch and use it in box", "feat"),
            ("Fix the footer on small screens", "fix"),
            ("fix(ui): footer", "fix"),
            ("feat!: drop Node 18", "feat"),
            ("Update vue to 3.5.13", "chore"),
            ("Add dependency zod", "chore"),
            ("Rename fetchRepo to loadRepo (3 files)", "refactor"),
            ("Format fmt.ts", "refactor"),
            ("Remove plain from autosplit.rs", "refactor"),
            ("Remove readme.md", "docs"),
            ("Update PLAN.md and README.md", "docs"),
            ("Update comments in api.ts", "docs"),
            ("Test highlightMatch", "test"),
            ("Update .footer in footer.css", "feat"),
        ];
        for (subject, want) in cases {
            assert_eq!(change_type(subject), want, "{subject}");
        }
    }

    #[test]
    fn names_follow_the_pattern() {
        assert_eq!(
            apply("", 0, "Add highlightMatch to search.ts"),
            "feat/highlight-match-search"
        );
        assert_eq!(
            apply("lea/{name}", 2, "Fix the footer on small screens"),
            "lea/footer-small"
        );
        assert_eq!(
            apply("{type}-{name}", 0, "fix(ui): Footer overlap"),
            "fix-footer-overlap"
        );
        assert_eq!(apply("{type}//{name}/", 0, "Update"), "feat/branch");
        assert_eq!(name_words("Fix: the footer", 4), "footer");
        assert_eq!(apply("", 0, "Update vue to 3.5.13"), "chore/vue-3-5-13");
        assert_eq!(
            name_words("Document layouts in README.md and PLAN.md", 4),
            "layouts-readme-plan"
        );
        assert_eq!(
            name_words("Search box using helper", 4),
            "search-box-using-helper"
        );
    }

    #[test]
    fn rules_are_checked() {
        let mut b = RepoBranching {
            pattern: "{type}/x".into(),
            ..Default::default()
        };
        assert!(problem(&b).unwrap().contains("{name}"));
        b.pattern = String::new();
        b.layout.kind = "timeboxed".into();
        b.layout.period = "sprint".into();
        b.layout.sprint_start = "5.1.2026".into();
        assert!(problem(&b).unwrap().contains("date"));
        b.layout.sprint_start = "2026-01-05".into();
        b.layout.sprint_days = 14;
        assert_eq!(problem(&b), None);
    }
}
