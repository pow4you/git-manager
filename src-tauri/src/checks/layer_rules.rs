//! The backend's layers (Rework: backend services and cache-first in PLAN.md), checked over
//! every source file:
//!
//! ```text
//! Commands (commands/) → Services (services/) → Git runner (git.rs) ══ git
//!                                ↓
//!                         Store (app.db, cache.db)
//! ```
//!
//! Each rule counts what still breaks it. A count may only go down. When a step lowers one, lower
//! its number in [`LEFT`] too, so it cannot creep back up; the failing test says which and names
//! what is left. The rework is done when every count is 0. The frontend has the same kind of
//! test in `src/layerRules.test.ts`.
//!
//! Test code is not checked: inline `#[cfg(test)] mod … {` blocks and the tests in `checks/`.

use std::fs;
use std::path::Path;

use regex::Regex;

/// What is left of each rule. Lower a number when a step brings its count down.
const LEFT: &[(&str, usize)] = &[
    // Only the git runner (`git.rs`) starts git. Other programs (IDEs, schtasks, winget) are
    // platform calls and may stay where they are.
    ("git_outside_runner", 0),
    // Modules that borrow the repository's state helpers (`now`, `git_path`, `state_dir`,
    // `read_json`, `write_json`, `current_branch`, `kind_in_progress`, `ensure_idle`,
    // `ensure_clean`) from `reshape`, the rebase module. They live in `repo_state` since step 2.
    ("reshape_helpers", 0),
    // Process-wide mutable statics (`Mutex`, `OnceLock`, `LazyLock`, atomics, `thread_local!`).
    // State belongs to the service that owns it (step 3). See `STATICS_ALLOWED` for the ones
    // that stay.
    ("statics", 0),
    // Commands that do work of their own instead of calling one service: any `if`, `match` or
    // loop, or more than two statements.
    ("commands_with_work", 0),
    // Modules that read or write their own JSON files instead of going through the store (step
    // 4). See `JSON_ALLOWED` for the files that stay.
    ("own_json_files", 0),
    // Modules that open a database themselves: `core/store/` does (step 4).
    ("databases_outside_store", 0),
    // Modules that run git with a bare path (`git::run(repo, ..)` and the like) instead of
    // through a `RepoCtx` (`ctx.run(..)`), which carries the runner tests can swap and puts the
    // call in the repository's lanes. (That every change is made in the write lane is checked
    // while the tests run: see `RepoCtx::in_lane`.)
    ("git_calls_without_ctx", 0),
    // Modules that make a context with `RepoCtx::open` instead of getting the app's
    // (`services.repo(..)`, `ctx.at(..)`): it would share no state with the others.
    ("contexts_of_their_own", 0),
    // Decisions made on git's human-readable words. Git translates them into the user's language
    // and rewords them between versions: use exit codes, ids, `--porcelain`, `--format` or `-z`.
    // Where git has nothing else, match the English (`core/git.rs` asks for it) and give the
    // reason in `WORDING_ALLOWED`.
    ("git_wording", 0),
];

/// Text with words in it that code may look for, as (path under `src/` or `*`, text, why).
const WORDING_ALLOWED: &[(&str, &str, &str)] = &[
    // Formats git never translates.
    ("*", "diff --git ", "patch format"),
    ("*", "Binary files ", "patch format"),
    ("*", "new file mode", "patch format"),
    ("*", "deleted file mode", "patch format"),
    ("services/changes/reading.rs", "diff --git a/", "patch format"),
    ("services/changes/reading.rs", "rename from ", "patch format"),
    ("services/changes/reading.rs", "rename to ", "patch format"),
    ("services/history/find.rs", "checkout: moving from ", "written to the reflog, always in English"),
    ("services/history/find.rs", "Branch: renamed ", "written to the reflog, always in English"),
    ("*", "WIP on ", "a stash's message, always in English"),
    ("services/undo/lost.rs", "index on ", "a stash's message, always in English"),
    ("services/undo/lost.rs", "untracked files on ", "a stash's message, always in English"),
    ("services/changes/contents.rs", "version https://git-lfs.github.com/spec/", "the LFS file format, never translated"),
    // Git says these only in words.
    ("core/git.rs", "LAZY_FETCH_OFF", "the exit code is the same as for any other failure"),
    ("core/git.rs", "BEFORE", "names the lock file; the exit code says nothing about locks"),
    ("core/git.rs", "': File exists", "names the lock file; the exit code says nothing about locks"),
    ("services/forge/outgoing.rs", "stale info", "why a push was refused, in words also with --porcelain"),
    ("services/repositories/mod.rs", "dubious ownership", "the exit code is 128, as for everything"),
    ("services/repositories/mod.rs", "not a git repository", "the exit code is 128, as for everything"),
    ("services/repositories/mod.rs", "git config --global --add safe.directory", "a command git names"),
    // Not git's words.
    ("core/git.rs", "Could not run git:", "the app's own error"),
    ("core/git.rs", "NOT_DOWNLOADED", "the app's own error"),
    ("services/app/updates.rs", "No available upgrade", "winget's; its exit code would be better"),
    ("services/app/updates.rs", "No newer package", "winget's; its exit code would be better"),
    ("services/app/updates.rs", "log is available", "winget's; only picks the line to show"),
    ("services/app/updates.rs", "exit code", "winget's; only picks the line to show"),
    ("services/changes/engine/units.rs", "pub use ", "source code"),
    ("services/changes/engine/units.rs", "extern crate ", "source code"),
    ("services/changes/engine/units.rs", "import type ", "source code"),
    ("services/changes/symbols.rs", "export default", "source code"),
];

/// Statics that stay, as `path:NAME` (the path under `src/`).
const STATICS_ALLOWED: &[(&str, &str)] = &[
    // The `log` crate takes only a `'static` logger.
    ("core/logging.rs:LOGGER", "the log crate needs a 'static logger"),
    // The panic hook runs without the app's state.
    (
        "services/app/feedback.rs:CRASH_DIR",
        "the panic hook has nothing else to reach",
    ),
    (
        "services/changes/symbols.rs:GRAMMARS",
        "compiled grammars and queries, the same for every app and repository",
    ),
];

/// Files that may keep their own JSON files, by their path under `src/`.
const JSON_ALLOWED: &[(&str, &str)] = &[
    (
        "services/rewrite/reshape.rs",
        "operation state in the git dir stays there (decided 2026-12-20)",
    ),
    (
        "services/undo/mod.rs",
        "undo and redo in the git dir stay there (decided 2026-12-20)",
    ),
    (
        "services/undo/timeline/mod.rs",
        "the operation log lives beside undo.json in the git dir",
    ),
    (
        "services/rewrite/recordings.rs",
        "which file each of git's recordings is about, beside them in the git dir",
    ),
    (
        "core/repo_state.rs",
        "read_json and write_json for the git dir's state folder; their callers are counted",
    ),
    (
        "services/app/feedback.rs",
        "crash reports are written by the panic hook, before any store is open",
    ),
    (
        "services/app/ide.rs",
        "reads the IDEs' own product-info.json and package.json",
    ),
];

/// A source file: its path under `src/` with `/` separators, and its code without test modules.
struct Source {
    path: String,
    code: String,
}

fn sources() -> Vec<Source> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let test_module =
        Regex::new(r"\n#\[cfg\(test\)\]\s*\n(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{").unwrap();
    let mut out = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let rel = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if matches!(
                rel.as_str(),
                "checks/fixture_tests.rs" | "checks/test_git.rs" | "checks/layer_rules.rs"
            ) || rel.ends_with("/tests.rs")
            {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            let code = test_module.split(&text).next().unwrap_or("").to_string();
            out.push(Source { path: rel, code });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn git_outside_runner(files: &[Source]) -> Vec<String> {
    let starts_git =
        Regex::new(r#"Command::new\(\s*(?:"git"|&?\s*(?:crate::)?git::program)"#).unwrap();
    files
        .iter()
        .filter(|f| f.path != "core/git.rs" && starts_git.is_match(&f.code))
        .map(|f| f.path.clone())
        .collect()
}

fn reshape_helpers(files: &[Source]) -> Vec<String> {
    const HELPERS: [&str; 9] = [
        "now",
        "git_path",
        "state_dir",
        "read_json",
        "write_json",
        "current_branch",
        "kind_in_progress",
        "ensure_idle",
        "ensure_clean",
    ];
    let list = Regex::new(r"reshape::\{([^}]*)\}").unwrap();
    let path = Regex::new(r"reshape::(\w+)").unwrap();
    files
        .iter()
        .filter(|f| f.path != "services/rewrite/reshape.rs")
        .filter_map(|f| {
            let mut used: Vec<&str> = list
                .captures_iter(&f.code)
                .flat_map(|c| {
                    c.get(1)
                        .unwrap()
                        .as_str()
                        .split(',')
                        .map(str::trim)
                        .collect::<Vec<_>>()
                })
                .chain(
                    path.captures_iter(&f.code)
                        .map(|c| c.get(1).unwrap().as_str()),
                )
                .filter(|n| HELPERS.contains(n))
                .collect();
            used.sort_unstable();
            used.dedup();
            (!used.is_empty()).then(|| format!("{} ({})", f.path, used.join(", ")))
        })
        .collect()
}

fn statics(files: &[Source]) -> Vec<String> {
    let item =
        Regex::new(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?static\s+(\w+)\s*:\s*([^=;]+)").unwrap();
    let local =
        Regex::new(r"thread_local!\s*\{\s*(?:pub(?:\([^)]*\))?\s+)?static\s+(\w+)").unwrap();
    let mutable = Regex::new(r"Mutex|RwLock|Cell|Atomic|OnceLock|LazyLock").unwrap();
    let mut out = Vec::new();
    for f in files {
        let names = item
            .captures_iter(&f.code)
            .filter(|c| mutable.is_match(&c[2]))
            .map(|c| c[1].to_string())
            .chain(local.captures_iter(&f.code).map(|c| c[1].to_string()));
        for name in names {
            let key = format!("{}:{name}", f.path);
            if !STATICS_ALLOWED.iter().any(|(k, _)| *k == key) {
                out.push(format!("{}:{name}", f.path));
            }
        }
    }
    out
}

/// The body of each `#[tauri::command]` function in `src`, with its name.
fn commands(code: &str) -> Vec<(String, String)> {
    let start = Regex::new(
        r"#\[tauri::command[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)",
    )
    .unwrap();
    let mut out = Vec::new();
    for c in start.captures_iter(code) {
        let after = c.get(0).unwrap().end();
        let Some(open) = code[after..].find('{').map(|i| after + i) else {
            continue;
        };
        let mut depth = 0;
        let mut close = open;
        for (i, ch) in code[open..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push((c[1].to_string(), code[open + 1..close].to_string()));
    }
    out
}

fn commands_with_work(files: &[Source]) -> Vec<String> {
    let control = Regex::new(r"\b(?:if|match|for|while|loop)\b").unwrap();
    let statement = Regex::new(r"(?m);\s*(?://.*)?$").unwrap();
    let mut out = Vec::new();
    for f in files
        .iter()
        .filter(|f| f.path == "lib.rs" || f.path.starts_with("commands/"))
    {
        for (name, body) in commands(&f.code) {
            let code: String = body
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            let statements = statement.find_iter(&code).count();
            if control.is_match(&code) || statements > 2 {
                out.push(format!("{}:{name}", f.path));
            }
        }
    }
    out
}

fn own_json_files(files: &[Source]) -> Vec<String> {
    let io = Regex::new(r"\bfs::(?:write|read|read_to_string|rename|copy)\b|File::(?:create|open)|OpenOptions|read_json|write_json").unwrap();
    let json = Regex::new(r"serde_json::(?:from_str|from_slice|from_reader|to_string|to_string_pretty|to_vec|to_vec_pretty|to_writer|to_writer_pretty)|read_json|write_json").unwrap();
    files
        .iter()
        .filter(|f| {
            !f.path.starts_with("core/store/") && !JSON_ALLOWED.iter().any(|(n, _)| *n == f.path)
        })
        .filter(|f| io.is_match(&f.code) && json.is_match(&f.code))
        .map(|f| f.path.clone())
        .collect()
}

fn databases_outside_store(files: &[Source]) -> Vec<String> {
    let opens = Regex::new(r"Connection::open|sqlite3?_open").unwrap();
    files
        .iter()
        .filter(|f| !f.path.starts_with("core/store/") && opens.is_match(&f.code))
        .map(|f| f.path.clone())
        .collect()
}

fn contexts_of_their_own(files: &[Source]) -> Vec<String> {
    files
        .iter()
        .filter(|f| f.path != "core/repo_ctx.rs" && !f.path.starts_with("checks/"))
        .filter(|f| f.code.contains("RepoCtx::open("))
        .map(|f| f.path.clone())
        .collect()
}

fn git_calls_without_ctx(files: &[Source]) -> Vec<String> {
    const RUNS: [&str; 16] = [
        "run",
        "run_raw",
        "run_env",
        "run_with_input",
        "run_with_input_raw",
        "run_with_input_env",
        "run_status",
        "try_run",
        "rev",
        "commit_of",
        "branch_tip",
        "is_ancestor",
        "subject",
        "git_dir",
        "run_progress_cancel",
        "remove_lock",
    ];
    let qualified =
        Regex::new(&format!(r"(?:\bgit::|\.git\(\)\s*\.)(?:{})\(", RUNS.join("|"))).unwrap();
    let imports = Regex::new(r"use crate::core::git::(?:\{([^}]*)\}|(\w+);)").unwrap();
    files
        .iter()
        .filter(|f| f.path != "core/git.rs" && f.path != "core/repo_ctx.rs")
        .filter(|f| {
            let imported: Vec<String> = imports
                .captures_iter(&f.code)
                .flat_map(|c| {
                    let list = c.get(1).or(c.get(2)).unwrap().as_str();
                    list.split(',')
                        .map(|n| n.trim().to_string())
                        .collect::<Vec<_>>()
                })
                .filter(|n| RUNS.contains(&n.as_str()))
                .collect();
            qualified.is_match(&f.code)
                || imported.iter().any(|n| {
                    Regex::new(&format!(r"(?:^|[^\w:.]){n}\("))
                        .unwrap()
                        .is_match(&f.code)
                })
        })
        .map(|f| f.path.clone())
        .collect()
}

/// The text code looks for in other text, as (path, text): literals of two words or more, and
/// constants looked for in an error. A `match` on git's words is not seen.
fn wording(files: &[Source]) -> Vec<(String, String)> {
    const LOOKS: &str = "(?:contains|starts_with|ends_with|strip_prefix|strip_suffix|find|rfind|split_once|matches)";
    let words = Regex::new(&format!(
        r#"\.{LOOKS}\(\s*"([^"\\]*[A-Za-z]{{2,}}:? [A-Za-z-]{{2,}}[^"\\]*)""#
    ))
    .unwrap();
    let constants = Regex::new(&format!(
        r"\b(?:e|err|error|stderr)(?:\.\w+\(\))*\s*\.{LOOKS}\(\s*([A-Z][A-Z_]+)\s*\)"
    ))
    .unwrap();
    files
        .iter()
        .filter(|f| !f.path.starts_with("checks/"))
        .flat_map(|f| {
            words
                .captures_iter(&f.code)
                .chain(constants.captures_iter(&f.code))
                .map(|c| (f.path.clone(), c[1].to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn git_wording(files: &[Source]) -> Vec<String> {
    wording(files)
        .into_iter()
        .filter(|(path, text)| {
            !WORDING_ALLOWED.iter().any(|(p, t, _)| (*p == "*" || p == path) && t == text)
        })
        .map(|(path, text)| format!("{path}: {text:?}"))
        .collect()
}

/// Compares what a rule found with its number in [`LEFT`].
fn check(rule: &str, found: Vec<String>) {
    let left = LEFT
        .iter()
        .find(|(r, _)| *r == rule)
        .map(|(_, n)| *n)
        .unwrap();
    let list: String = found.iter().map(|p| format!("\n  {p}")).collect();
    assert!(
        found.len() <= left,
        "{rule} went up to {}: move it behind a service (PLAN.md, Rework: backend){list}",
        found.len()
    );
    assert_eq!(
        found.len(),
        left,
        "{rule} went down to {}: set it to {} in LEFT in src-tauri/src/checks/layer_rules.rs{list}",
        found.len(),
        found.len()
    );
}

#[test]
fn rule_git_outside_runner() {
    check("git_outside_runner", git_outside_runner(&sources()));
}

#[test]
fn rule_reshape_helpers() {
    check("reshape_helpers", reshape_helpers(&sources()));
}

#[test]
fn rule_statics() {
    check("statics", statics(&sources()));
}

#[test]
fn rule_commands_with_work() {
    check("commands_with_work", commands_with_work(&sources()));
}

#[test]
fn rule_git_calls_without_ctx() {
    check("git_calls_without_ctx", git_calls_without_ctx(&sources()));
}

#[test]
fn rule_own_json_files() {
    check("own_json_files", own_json_files(&sources()));
}

#[test]
fn rule_databases_outside_store() {
    check("databases_outside_store", databases_outside_store(&sources()));
}

#[test]
fn rule_contexts_of_their_own() {
    check("contexts_of_their_own", contexts_of_their_own(&sources()));
}

#[test]
fn rule_git_wording() {
    let files = sources();
    let found = git_wording(&files);
    assert!(
        found.is_empty(),
        "Do not decide on git's words: they depend on the user's language. Use exit codes, ids, \
         --porcelain, --format or -z. If git has nothing else, add the text and the reason to \
         WORDING_ALLOWED in src-tauri/src/checks/layer_rules.rs:\n  {}",
        found.join("\n  ")
    );
    check("git_wording", found);
    let used = wording(&files);
    for (path, text, _) in WORDING_ALLOWED {
        assert!(
            used.iter().any(|(p, t)| (*path == "*" || p == path) && t == text),
            "{path} does not look for {text:?} any more: take it out of WORDING_ALLOWED"
        );
    }
}

#[test]
fn finds_the_source_files() {
    let files = sources();
    assert!(files.len() > 50, "only {} files", files.len());
    assert!(files.iter().any(|f| f.path == "lib.rs"));
    assert!(files.iter().any(|f| f.path == "services/forge/http.rs"));
    // Test modules are cut off: undo/mod.rs ends with one.
    let undo = files.iter().find(|f| f.path == "services/undo/mod.rs").unwrap();
    assert!(!undo.code.contains("#[cfg(test)]"));
}

#[test]
fn finds_every_command() {
    // In lib.rs and, once their group moved, in commands/.
    let found: usize = sources()
        .iter()
        .filter(|f| f.path == "lib.rs" || f.path.starts_with("commands/"))
        .map(|f| commands(&f.code).len())
        .sum();
    assert!(found > 150, "only {found} commands");
}

#[test]
fn reads_the_rules_on_samples() {
    let src = |path: &str, code: &str| {
        vec![Source {
            path: path.into(),
            code: code.into(),
        }]
    };
    assert_eq!(
        git_outside_runner(&src("x.rs", r#"Command::new("git").arg("status")"#)).len(),
        1
    );
    assert_eq!(
        git_outside_runner(&src("x.rs", r#"Command::new("schtasks")"#)).len(),
        0
    );
    assert_eq!(
        git_outside_runner(&src("core/git.rs", r#"Command::new("git")"#)).len(),
        0
    );
    // How the lost stashes were found until 2026-12-24, and not in German.
    assert_eq!(
        git_wording(&src("x.rs", r#"l.strip_prefix("dangling commit ")"#)),
        vec![r#"x.rs: "dangling commit ""#]
    );
    assert_eq!(git_wording(&src("x.rs", "err.to_lowercase().contains(REFUSED)")).len(), 1);
    assert_eq!(git_wording(&src("x.rs", r#"err.contains("not a git repository")"#)).len(), 1);
    assert_eq!(git_wording(&src("x.rs", r#"l.strip_prefix("refs/heads/")"#)).len(), 0);
    assert_eq!(git_wording(&src("x.rs", r#"l.starts_with("diff --git ")"#)).len(), 0);
    assert_eq!(
        reshape_helpers(&src(
            "x.rs",
            "use crate::services::rewrite::reshape::{ensure_idle, OperationState};\nreshape::now();"
        )),
        vec!["x.rs (ensure_idle, now)"]
    );
    assert_eq!(
        reshape_helpers(&src("x.rs", "use crate::services::rewrite::reshape::OperationState;")).len(),
        0
    );
    assert_eq!(
        statics(&src(
            "x.rs",
            "static A: Mutex<()> = Mutex::new(());\nstatic B: &str = \"b\";"
        )),
        vec!["x.rs:A"]
    );
    assert_eq!(
        statics(&src(
            "core/logging.rs",
            "static LOGGER: OnceLock<L> = OnceLock::new();"
        ))
        .len(),
        0
    );
    let thin = "#[tauri::command]\nasync fn a(repo: String) -> Result<(), String> {\n    let p = path(repo);\n    blocking(move || x::a(&p)).await\n}";
    let busy = "#[tauri::command]\nasync fn b(repo: String) -> Result<(), String> {\n    if repo.is_empty() { return Ok(()); }\n    blocking(move || x::b()).await\n}";
    let opens = "let c = Connection::open(path)?;";
    assert_eq!(databases_outside_store(&src("x.rs", opens)).len(), 1);
    assert_eq!(databases_outside_store(&src("core/store/mod.rs", opens)).len(), 0);
    let own = "fn f(p: &Path) { RepoCtx::open(p).run(&[]) }";
    assert_eq!(contexts_of_their_own(&src("services/tags/mod.rs", own)).len(), 1);
    let given = "fn f(c: &RepoCtx, p: &Path) { c.at(p).run(&[]) }";
    assert_eq!(contexts_of_their_own(&src("services/tags/mod.rs", given)).len(), 0);
    assert_eq!(commands_with_work(&src("lib.rs", thin)).len(), 0);
    assert_eq!(commands_with_work(&src("lib.rs", busy)), vec!["lib.rs:b"]);
    assert_eq!(
        own_json_files(&src("x.rs", "fs::write(p, serde_json::to_string(&v)?)")).len(),
        1
    );
    assert_eq!(
        own_json_files(&src("services/undo/mod.rs", "fs::write(p, serde_json::to_string(&v)?)")).len(),
        0
    );
    let git_call = "let out = git::run(repo, &[\"status\"])?;";
    let imported = "use crate::core::git::{rev, records};\nlet h = rev(repo, \"HEAD\");";
    let past_the_lanes = "let out = ctx.git().run(path, &[\"add\", \"a\"])?;";
    let through_ctx = "use crate::core::git::records;\nlet out = ctx.run(&[\"status\"])?;";
    assert_eq!(git_calls_without_ctx(&src("x.rs", git_call)).len(), 1);
    assert_eq!(git_calls_without_ctx(&src("x.rs", imported)).len(), 1);
    assert_eq!(git_calls_without_ctx(&src("x.rs", past_the_lanes)).len(), 1);
    assert_eq!(git_calls_without_ctx(&src("x.rs", through_ctx)).len(), 0);
}
