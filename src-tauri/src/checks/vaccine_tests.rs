//! Small doses of strange text, so that the app is immune to it: Unicode that joins, reorders or
//! hides, control characters, and text that would be a command, an option, a query or a page if
//! anything took it as more than text. Everything goes through real git in throwaway repositories.

use crate::checks::test_git::{set_author, sh, works};
use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::RepoCtx;
use crate::services::rewrite::reshape::{self, Step};
use crate::services::rewrite::{commits, receipt, redate, resplit};
use crate::services::{branches, changes, history, sync, tags};

/// One-line texts. `PWNED` is a file that only a shell would make.
const TEXTS: &[(&str, &str)] = &[
    ("joined emoji", "👩🏽‍🚀 🏳️‍⚧️ 👨‍👩‍👧‍👦 🇪🇺 1️⃣"),
    ("tag flag", "🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}"),
    ("stacked marks", "Z\u{351}\u{36b}\u{343}\u{36a}a\u{302}\u{34a}\u{317}l\u{334}\u{321}g\u{30d}\u{328}o\u{35b}\u{31c}"),
    ("composed", "caf\u{e9} \u{1e9b}\u{323}"),
    ("decomposed", "cafe\u{301} \u{17f}\u{323}\u{307}"),
    ("jamo", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}"),
    ("right to left", "שלום עולם العربية"),
    ("direction override", "invoice\u{202e}gpj.exe"),
    ("direction isolates", "a\u{2067}b\u{2066}c"),
    ("zero width", "a\u{200b}b\u{200d}c\u{2060}d\u{feff}e"),
    ("line and paragraph separator", "one\u{2028}two\u{2029}three\u{85}four"),
    ("private use and noncharacter", "x\u{e000}\u{f8ff}\u{ffff}\u{10ffff}y"),
    ("other spaces", "a\u{a0}b\u{3000}c\u{2003}d"),
    ("field separator", "a\u{1f}b\u{1f}c"),
    ("record separator", "a\u{1e}b"),
    ("other controls", "a\u{1}\u{7}\u{8}\u{b}\u{c}\u{1b}[31mred\u{1b}[0m\u{7f}b"),
    ("shell", "$(touch PWNED) `touch PWNED`; touch PWNED & touch PWNED | touch PWNED"),
    ("shell quotes", "'; touch PWNED; ' \"; touch PWNED; \" \\"),
    ("shell variables", "${IFS} $HOME %PATH% !PATH! ^& %^errorlevel%"),
    ("option", "--amend"),
    ("option with a program", "--upload-pack=touch PWNED"),
    ("comment", "#123 is fixed"),
    ("todo", "exec touch PWNED"),
    ("format", "%H%n%x00%s {branch} {0} $1 $& \\1 @:app.title | a | b"),
    ("sql", "'; DROP TABLE commit_check; -- \" OR 1=1"),
    ("page", "<img src=x onerror=alert(1)><script>alert(1)</script>&lt;b&gt;"),
    ("template", "{{constructor.constructor('alert(1)')()}} __proto__"),
    ("link", "javascript:alert(1)"),
    ("stash wording", "On main: WIP on main: x"),
    ("autosquash", "fixup! first"),
    ("diff", "diff --git a/x b/x"),
];

/// Git on a Mac puts letters and their marks together in names and in what it is started with, as the
/// Mac's keyboard does; there these come back the same to read, but not byte by byte.
fn put_together(name: &str) -> bool {
    cfg!(target_os = "macos") && ["stacked marks", "decomposed", "jamo"].contains(&name)
}

/// Notes what went wrong and goes on, so one run shows everything.
#[derive(Default)]
struct Findings(Vec<String>);

impl Findings {
    fn same<T: PartialEq + std::fmt::Debug>(&mut self, what: &str, got: T, want: T) {
        if got != want {
            self.0.push(format!("{what}: got {got:?}, want {want:?}"));
        }
    }
    fn ok<T>(&mut self, what: &str, r: Result<T, String>) -> Option<T> {
        r.map_err(|e| self.0.push(format!("{what}: {e}"))).ok()
    }
    /// Nothing ran a command either.
    fn end(mut self, r: &TestRepo) {
        for dir in [&r.root, &r.dir, &std::env::current_dir().unwrap()] {
            if dir.join("PWNED").exists() {
                self.0.push(format!("a command ran in {}", dir.display()));
            }
        }
        assert!(self.0.is_empty(), "{} findings:\n{}", self.0.len(), self.0.join("\n"));
    }
}

fn ctx(r: &TestRepo) -> RepoCtx {
    RepoCtx::open(&r.dir)
}

/// A commit with exactly this message and author, as another program could make it.
fn raw_commit(r: &TestRepo, author: &str, message: &str) -> String {
    let (tree, parent) = (r.git(&["rev-parse", "HEAD^{tree}"]), r.git(&["rev-parse", "HEAD"]));
    let who = format!("{author} <a@example.invalid> 1700000000 +0000");
    let path = r.root.join("raw-commit");
    std::fs::write(&path, format!("tree {tree}\nparent {parent}\nauthor {who}\ncommitter {who}\n\n{message}\n")).unwrap();
    let hash = r.git(&["hash-object", "-t", "commit", "-w", "--literally", &path.to_string_lossy()]);
    r.git(&["update-ref", "HEAD", &hash]);
    hash
}

#[test]
fn strange_messages_and_authors_come_back_as_they_are() {
    let r = TestRepo::new("vaccine-read").with_origin();
    r.git(&["switch", "-q", "-c", "work"]);
    let made: Vec<(&str, &str, String)> = TEXTS.iter().map(|(n, t)| (*n, *t, raw_commit(&r, &format!("A {t} Z").replace(['<', '>'], ""), &format!("{t}\n\nbody {t}")))).collect();
    let ctx = ctx(&r);
    let mut f = Findings::default();
    let graph = history::graph::load(&ctx, 500).unwrap();
    f.same("rows in the graph", graph.rows.len(), TEXTS.len() + 1);
    let plan = reshape::load_plan(&ctx, None, 0).unwrap();
    f.same("commits in reshape", plan.commits.len(), TEXTS.len());
    let split = resplit::load(&ctx, "work", None).unwrap();
    f.same("commits in resplit", split.commits.len(), TEXTS.len());
    let dates = redate::load(&ctx, "work").unwrap();
    f.same("commits in redate", dates.commits.len(), TEXTS.len());
    for (name, text, hash) in &made {
        let author = format!("A {text} Z").replace(['<', '>'], "");
        let message = format!("{text}\n\nbody {text}");
        match graph.rows.iter().find(|c| c.hash == *hash) {
            Some(c) => {
                f.same(&format!("{name}: graph"), (c.subject.as_str(), c.author.as_str(), c.time, c.has_body), (*text, author.as_str(), 1_700_000_000, true));
            }
            None => f.0.push(format!("{name}: not in the graph")),
        }
        if let Some(d) = f.ok(&format!("{name}: detail"), history::graph::detail(&ctx, hash)) {
            f.same(&format!("{name}: detail"), (d.message.trim_end(), d.author.as_str(), d.committer.as_str(), d.commit_time), (message.as_str(), author.as_str(), author.as_str(), 1_700_000_000));
        }
        let shown = plan.commits.iter().find(|c| c.hash == *hash).map(|c| (c.message.as_str(), c.author.as_str(), c.time));
        f.same(&format!("{name}: reshape"), shown, Some((message.as_str(), author.as_str(), 1_700_000_000)));
        let shown = split.commits.iter().find(|c| c.hash == *hash).map(|c| c.subject.as_str());
        f.same(&format!("{name}: resplit"), shown, Some(*text));
        let shown = dates.commits.iter().find(|c| c.hash == *hash).map(|c| c.subject.as_str());
        f.same(&format!("{name}: redate"), shown, Some(*text));
        if put_together(name) {
            continue;
        }
        let hits = history::find::search_commits(&ctx, text, 50);
        let hit = hits.iter().find(|h| h.hash == *hash).map(|h| (h.subject.as_str(), h.author.as_str(), h.date));
        f.same(&format!("{name}: search"), hit, Some((*text, author.as_str(), 1_700_000_000)));
        let found = history::find::graph_search(&ctx, text, false, 50, None).hashes.contains(hash);
        f.same(&format!("{name}: graph search"), found, true);
        // Only looked for, not in any file.
        history::find::graph_search(&ctx, text, true, 50, None);
        history::find::graph_search(&ctx, &format!("path:{text}"), false, 50, None);
    }
    f.end(&r);
}

#[test]
fn a_message_cannot_forge_a_commit() {
    let r = TestRepo::new("vaccine-forge").with_origin();
    r.git(&["switch", "-q", "-c", "work"]);
    let fake = "f".repeat(40);
    let u = '\u{1f}';
    let e = '\u{1e}';
    // The end of a record and a whole record more, in each order of fields the app asks for.
    let text = format!("real{e}{fake}{u}{u}Boss{u}boss@example.invalid{u}1700000000{u}Approved{u}{e}{fake}{u}Boss{u}1700000000{u}Approved{e}{fake}{u}{u}Boss{u}1700000000{u}Approved{e}={u}{fake}{u}{u}Approved{e}");
    let hash = raw_commit(&r, "Someone", &text);
    let ctx = ctx(&r);
    let mut f = Findings::default();
    let hashes: Vec<String> = history::graph::load(&ctx, 50).unwrap().rows.into_iter().map(|c| c.hash).collect();
    f.same("graph", hashes, vec![hash.clone(), r.git(&["rev-parse", "main"])]);
    let plan = reshape::load_plan(&ctx, None, 0).unwrap();
    f.same("reshape", plan.commits.iter().map(|c| c.hash.clone()).collect(), vec![hash.clone()]);
    let split = resplit::load(&ctx, "work", None).unwrap();
    f.same("resplit", split.commits.iter().map(|c| c.hash.clone()).collect(), vec![hash.clone()]);
    let steps = [Step { hash: hash.clone(), action: "reword".into(), message: Some("plain".into()) }];
    if let Some(got) = f.ok("receipt", receipt::reshape(&ctx, &plan.base, &steps)) {
        f.same("receipt", got.commits.into_iter().map(|c| c.hash).collect(), vec![hash.clone()]);
    }
    f.end(&r);
}

#[test]
fn strange_text_typed_into_the_app_is_kept_as_text() {
    let r = TestRepo::new("vaccine-type");
    let ctx = ctx(&r);
    let mut f = Findings::default();
    for (i, (name, text)) in TEXTS.iter().enumerate() {
        let message = format!("{text}\n\nbody {text}");
        r.write("a.txt", &format!("{i}\n"));
        f.ok(&format!("{name}: stage"), changes::stage_files(&ctx, &["a.txt".into()]));
        if f.ok(&format!("{name}: commit"), changes::commit(&ctx, &message)).is_some() {
            // Git takes characters that Unicode leaves out for another encoding.
            if !text.contains('\u{ffff}') {
                f.same(&format!("{name}: commit"), r.git(&["log", "-1", "--format=%B"]), message.trim().to_string());
            }
        }
        r.write("a.txt", &format!("{i} stashed\n"));
        if let Some(s) = f.ok(&format!("{name}: stash"), sync::stash_save(&ctx, text, true)) {
            let message = if put_together(name) { s.message.as_str() } else { text };
            f.same(&format!("{name}: stash"), (s.message.as_str(), s.branch.as_deref(), s.time > 0), (message, Some("main"), true));
            f.ok(&format!("{name}: stash drop"), sync::stash_drop(&ctx, &s.hash));
        }
        r.git(&["checkout", "-q", "--", "."]);
        let tag = format!("t{i}");
        if f.ok(&format!("{name}: tag"), tags::create(&ctx, &tag, "HEAD", text)).is_some() && !put_together(name) {
            f.same(&format!("{name}: tag"), r.git(&["tag", "-l", "--format=%(contents)", &tag]), text.trim().to_string());
        }
    }
    f.end(&r);
}

#[test]
fn strange_messages_survive_a_reshape() {
    let r = TestRepo::new("vaccine-reshape");
    let base = r.git(&["rev-parse", "HEAD"]);
    r.git(&["switch", "-q", "-c", "work"]);
    let hashes: Vec<String> = (0..TEXTS.len()).map(|i| r.commit(&format!("f{i}.txt"), "x\n", &format!("plain {i}"))).collect();
    let want: Vec<String> = TEXTS.iter().map(|(_, t)| format!("{t}\n\nexec touch PWNED\n# a heading\n{t}")).collect();
    let steps: Vec<Step> =
        hashes.iter().zip(&want).map(|(h, m)| Step { hash: h.clone(), action: "reword".into(), message: Some(m.clone()) }).collect();
    let ctx = ctx(&r);
    let mut f = Findings::default();
    if f.ok("apply", reshape::apply(&ctx, "work", &base, &steps, "Reshape")).is_some() {
        let now = r.git(&["rev-list", "--reverse", &format!("{base}..HEAD")]);
        f.same("commits", now.lines().count(), TEXTS.len());
        for (hash, (want, (name, _))) in now.lines().zip(want.iter().zip(TEXTS)) {
            if want.contains('\u{ffff}') {
                continue;
            }
            f.same(&format!("{name}: reworded"), r.git(&["log", "-1", "--format=%B", hash]), want.trim().to_string());
        }
    }
    f.end(&r);
}

#[test]
fn strange_names_are_made_as_typed_or_refused() {
    let r = TestRepo::new("vaccine-names");
    let ctx = ctx(&r);
    let mut f = Findings::default();
    for (name, text) in TEXTS.iter().filter(|(n, _)| !put_together(n)) {
        // As typed, and with what is never allowed taken out, so that more of it gets through.
        let allowed: String = text.chars().filter(|c| !c.is_ascii_control() && !" ~^:?*[\\".contains(*c)).collect();
        for typed in [text.to_string(), allowed.trim_start_matches('-').to_string()] {
            let before = r.git(&["for-each-ref", "--format=%(refname)"]);
            match commits::create_branch(&ctx, &typed, "HEAD", true) {
                Ok(_) => {
                    f.same(&format!("{name}: branch"), r.git(&["symbolic-ref", "--short", "HEAD"]), typed.clone());
                    let listed = branches::list(&ctx).unwrap().branches.iter().any(|b| b.name == typed);
                    f.same(&format!("{name}: listed"), listed, true);
                    if let Some(p) = f.ok(&format!("{name}: reshape on it"), reshape::load_plan(&ctx, None, 0)) {
                        f.same(&format!("{name}: reshape on it"), p.branch, typed.clone());
                    }
                    let next = format!("{typed}-2");
                    f.ok(&format!("{name}: rename"), commits::rename_branch(&ctx, &typed, &next));
                    r.git(&["switch", "-q", "main"]);
                    f.ok(&format!("{name}: delete"), commits::delete_branch(&ctx, &next));
                }
                Err(e) => f.same(&format!("{name}: refused ({e}) but changed"), r.git(&["for-each-ref", "--format=%(refname)"]), before),
            }
            r.git(&["switch", "-q", "main"]);
            if tags::create(&ctx, &typed, "HEAD", "").is_ok() {
                f.same(&format!("{name}: tag"), r.git(&["tag", "-l"]), typed.clone());
                f.ok(&format!("{name}: tag delete"), tags::delete(&ctx, &typed));
            }
        }
        // Where a branch, a commit or a file is asked for.
        for r in [history::graph::detail(&ctx, text).map(drop), commits::checkout_commit(&ctx, text).map(drop), reshape::load_plan(&ctx, Some(text), 0).map(drop)] {
            f.same(&format!("{name}: taken for a commit"), r.is_err(), true);
        }
    }
    f.end(&r);
}

/// Files with strange names, also ones that git quotes or takes for a pattern.
#[cfg(unix)]
#[test]
fn strange_file_names_are_one_file_each() {
    let r = TestRepo::new("vaccine-files");
    let ctx = ctx(&r);
    let mut f = Findings::default();
    let more = [
        ("newline", "a\nb.txt"), ("tab", "a\tb.txt"), ("quote", "a\"b.txt"), ("backslash", "a\\b.txt"), ("dash", "-rf"),
        ("pattern", "*"), ("class", "[a-z].txt"), ("magic", ":(glob)**"), ("top", ":/"), ("exclude", ":!a.txt"),
        ("spaces", " a "), ("arrow", "a -> b"), ("quoted", "\"a\""), ("dev null", "dev/null"),
    ];
    let all: Vec<(&str, String)> =
        TEXTS.iter().map(|(n, t)| (*n, t.replace('/', "_"))).chain(more.map(|(n, t)| (n, t.to_string()))).collect();
    for (name, file) in &all {
        if put_together(name) {
            continue;
        }
        // APFS and HFS+ refuse some characters in names; those cannot be there.
        let path = r.dir.join(file);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        r.write("witness.txt", "not chosen\n");
        if std::fs::write(&path, "one\ntwo\n").is_err() {
            r.git(&["clean", "-qfd"]);
            continue;
        }
        let paths = [file.clone()];
        let listed = |c: &RepoCtx| changes::status(c).unwrap().into_iter().map(|s| (s.path, s.staged)).collect::<Vec<_>>();
        f.same(&format!("{name}: listed"), listed(&ctx).iter().any(|(p, _)| p == file), true);
        f.ok(&format!("{name}: diff"), changes::file_diff(&ctx, file, true));
        if f.ok(&format!("{name}: stage"), changes::stage_files(&ctx, &paths)).is_some() {
            let staged: Vec<String> = listed(&ctx).into_iter().filter(|(_, s)| s == "all").map(|(p, _)| p).collect();
            f.same(&format!("{name}: staged only it"), staged, paths.to_vec());
            f.ok(&format!("{name}: unstage"), changes::unstage_files(&ctx, &paths));
            f.same(&format!("{name}: unstaged"), listed(&ctx).iter().all(|(_, s)| s == "none"), true);
            f.ok(&format!("{name}: stage again"), changes::stage_files(&ctx, &paths));
            f.ok(&format!("{name}: commit"), changes::commit(&ctx, "with the file"));
            if let Some(d) = f.ok(&format!("{name}: detail"), history::graph::detail(&ctx, &r.git(&["rev-parse", "HEAD"]))) {
                f.same(&format!("{name}: detail"), d.files.iter().map(|x| x.path.clone()).collect::<Vec<_>>(), paths.to_vec());
            }
            std::fs::write(&path, "one\nchanged\n").unwrap();
            if let Some(d) = f.ok(&format!("{name}: diff of a change"), changes::file_diff(&ctx, file, false)) {
                f.same(&format!("{name}: diff has the change"), d.unstaged.hunks.iter().flat_map(|h| &h.lines).any(|l| l.text == "changed"), true);
            }
            f.ok(&format!("{name}: discard"), changes::discard::discard(&ctx, &paths));
            f.same(&format!("{name}: discarded"), std::fs::read_to_string(&path).unwrap_or_default(), "one\ntwo\n".into());
            f.same(&format!("{name}: the other file stayed"), r.dir.join("witness.txt").exists(), true);
        }
        r.git(&["reset", "-q", "--hard"]);
        r.git(&["clean", "-qfd"]);
    }
    f.end(&r);
}

/// A repository in a folder with a strange name: reshape hands paths to git's shell there.
#[cfg(unix)]
#[test]
fn reshape_works_in_a_folder_with_a_strange_name() {
    let r = TestRepo::new("vaccine-folder");
    let mut f = Findings::default();
    for (i, name) in ["it's here", "$(touch PWNED)", "`touch PWNED`; touch PWNED", "a \"b\" \\ c", "👩🏽‍🚀 \u{202e}x"].iter().enumerate() {
        let dir = r.root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        set_author(&dir);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        sh(&dir, &["commit", "-q", "--allow-empty", "-m", "second"]);
        let (base, tip) = (sh(&dir, &["rev-parse", "HEAD~1"]), sh(&dir, &["rev-parse", "HEAD"]));
        let ctx = RepoCtx::open(&dir);
        let steps = [Step { hash: tip, action: "reword".into(), message: Some(format!("new {i}")) }];
        if f.ok(&format!("{name:?}"), reshape::apply(&ctx, "main", &base, &steps, "Reshape")).is_some() {
            f.same(name, sh(&dir, &["log", "-1", "--format=%s"]), format!("new {i}"));
        }
    }
    f.end(&r);
}

#[test]
fn a_message_that_starts_with_a_number_sign_survives_conflicts() {
    let r = TestRepo::new("vaccine-conflict");
    let text = "#12 is fixed\n\n# a heading\n#13 too";
    let ctx = ctx(&r);
    let mut f = Findings::default();
    r.git(&["switch", "-q", "-c", "work"]);
    r.write("a.txt", "work\n");
    r.git(&["commit", "-q", "-a", "--cleanup=whitespace", "-m", text]);
    let tip = r.git(&["rev-parse", "HEAD"]);
    r.git(&["switch", "-q", "main"]);
    r.commit("a.txt", "main\n", "other");
    let start = r.git(&["rev-parse", "HEAD"]);
    let resolve = |f: &mut Findings, what: &str, want: &str| {
        f.same(&format!("{what}: stopped"), reshape::state(&ctx).unwrap().kind != "none", true);
        r.write("a.txt", &format!("{what}\n"));
        r.git(&["add", "a.txt"]);
        f.ok(what, reshape::continue_op(&ctx));
        f.same(&format!("{what}: ended"), reshape::state(&ctx).unwrap().kind, "none".into());
        f.same(what, r.git(&["log", "-1", "--format=%B"]), want.to_string());
    };

    f.ok("copy", commits::copy_commit(&ctx, &tip, "main", true));
    resolve(&mut f, "copy", text);
    r.git(&["reset", "-q", "--hard", &start]);

    let lane = ctx.write_lane();
    let _ = ctx.run(&["merge", "--no-ff", "--no-edit", "-m", "#5 merged", "work"]);
    drop(lane);
    resolve(&mut f, "merge", "#5 merged");
    r.git(&["reset", "-q", "--hard", &start]);

    r.git(&["switch", "-q", "work"]);
    let lane = ctx.write_lane();
    let _ = ctx.run(&["rebase", "main"]);
    drop(lane);
    resolve(&mut f, "rebase", text);
    r.git(&["reset", "-q", "--hard", &tip]);

    // Started in a terminal, git's notes are comments; they do not end up in the message.
    r.git(&["commit", "-q", "--amend", "-m", "plain"]);
    f.same("started elsewhere", works(&r.dir, &["rebase", "main"]), false);
    resolve(&mut f, "rebase from a terminal", "plain");
    f.end(&r);
}

/// A sign-in for one host cannot be made to ask for, or hand over, that of another.
#[test]
fn a_line_break_cannot_change_whose_sign_in_is_asked_for() {
    let asked = crate::services::forge::auth::request("evil.example\nhost=github.com", "me\r\nhost=github.com\0");
    assert_eq!(asked, "protocol=https\nhost=evil.example\nusername=me\n\n");
}
