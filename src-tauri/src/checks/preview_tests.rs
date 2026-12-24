//! The previews of M42 against real repositories: the divergence story and the force push it
//! offers, the push and commit receipts, the conflict radar, and discarding.

use crate::checks::test_git::sh;
use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::RepoCtx;
use crate::core::store::Db;
use crate::services::accounts::{Accounts, Profile};
use crate::services::changes::{discard, receipt, status};
use crate::services::forge::outgoing;
use crate::services::rewrite::radar;
use crate::services::sync;
use crate::services::undo::archive;

fn ctx(r: &TestRepo) -> RepoCtx {
    RepoCtx::open(&r.dir)
}

/// Another clone of `origin` pushes a commit to `main`.
fn someone_pushes(r: &TestRepo, file: &str, message: &str) {
    let other = r.root.join("other");
    if !other.exists() {
        sh(&r.root, &["clone", "-q", "origin.git", "other"]);
    }
    std::fs::write(other.join(file), message).unwrap();
    sh(&other, &["add", "."]);
    // At another time than the same work here: within one second it would be the same commit.
    sh(&other, &["commit", "-q", "--date=2026-01-02T03:04:05Z", "-m", message]);
    sh(&other, &["push", "-q", "origin", "HEAD:main"]);
}

fn subjects(list: &[outgoing::OutCommit]) -> Vec<&str> {
    list.iter().map(|c| c.subject.as_str()).collect()
}

#[test]
fn both_sides_are_told_apart_and_a_force_push_insists_on_what_was_shown() {
    let r = TestRepo::new("story").with_origin();
    someone_pushes(&r, "same.txt", "same work");
    someone_pushes(&r, "theirs.txt", "theirs");
    r.commit("same.txt", "same work", "same work");
    r.commit("ours.txt", "ours", "ours");
    let ctx = ctx(&r);
    let d = sync::pull_check(&ctx).unwrap();
    assert_eq!((d.ahead, d.behind), (2, 2));
    let story = sync::story(&ctx, "origin/main").unwrap();
    let of = |side: &[sync::story::SideCommit]| -> Vec<(String, bool)> {
        side.iter().map(|c| (c.subject.clone(), c.same)).collect()
    };
    assert_eq!(of(&story.ours), [("ours".into(), false), ("same work".into(), true)]);
    assert_eq!(of(&story.theirs), [("theirs".into(), false), ("same work".into(), true)]);

    let plan = outgoing::receipt(&ctx, "main", true).unwrap();
    assert_eq!(subjects(&plan.commits), ["ours", "same work"]);
    assert_eq!(subjects(&plan.theirs), ["theirs", "same work"]);
    let seen = plan.lease.unwrap();
    assert_eq!(seen, r.git(&["rev-parse", "origin/main"]));

    // Someone pushes after the receipt was shown, and a fetch even brings that in: refused.
    someone_pushes(&r, "late.txt", "late");
    r.git(&["fetch", "-q"]);
    let late = r.git(&["rev-parse", "origin/main"]);
    let refused = outgoing::push(&ctx, "main", Some(&seen)).unwrap_err();
    assert!(refused.contains("has changed since it was shown"), "{refused}");
    assert_eq!(r.git(&["ls-remote", "origin", "refs/heads/main"]).split('\t').next(), Some(late.as_str()));

    outgoing::push(&ctx, "main", Some(&late)).unwrap();
    assert_eq!(r.git(&["rev-parse", "origin/main"]), r.git(&["rev-parse", "main"]));
    let kept = archive::list(&ctx, 30);
    assert_eq!((kept[0].name.as_str(), &kept[0].hash), ("origin/main-replaced", &late));
    archive::restore(&ctx, &kept[0].ref_name).unwrap();
    assert_eq!(r.git(&["rev-parse", "main-replaced"]), late);
}

#[test]
fn the_push_receipt_names_what_goes_out() {
    let r = TestRepo::new("push-receipt").with_origin();
    let ctx = ctx(&r);
    let origin = r.git(&["remote", "get-url", "origin"]);
    r.git(&["switch", "-q", "-c", "feat"]);
    let token = format!("{}a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8", "ghp_");
    let leak = r.commit("conf/app.env", &format!("a=1\nkey={token}\n"), "add config");
    r.commit("conf/app.env", "a=1\n", "remove it again");
    std::fs::write(r.dir.join("logo.png"), [0u8, 1, 2, 3]).unwrap();
    std::fs::write(r.dir.join("dump.sql"), "x\n".repeat(700_000)).unwrap();
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "assets"]);

    let p = outgoing::receipt(&ctx, "feat", false).unwrap();
    assert!(p.new_branch && p.lease.is_none() && p.fetch_url.is_none());
    assert_eq!((p.remote.as_str(), p.remote_branch.as_str(), p.url.as_str()), ("origin", "feat", origin.as_str()));
    assert_eq!(subjects(&p.commits), ["assets", "remove it again", "add config"]);
    let files: Vec<_> = p.files.iter().map(|f| (f.path.as_str(), f.large, f.binary)).collect();
    assert_eq!(files, [("dump.sql", true, false), ("logo.png", false, true)]);
    // Taking it out later does not help: the commit that adds it goes out too.
    assert_eq!(p.findings.len(), 1);
    let f = &p.findings[0];
    assert_eq!((f.path.as_str(), f.line, &f.commit), ("conf/app.env", 2, &leak));
    assert!(!format!("{p:?}").contains(&token));

    // What the remote has under another name does not go out again.
    outgoing::push(&ctx, "feat", None).unwrap();
    r.git(&["branch", "copy"]);
    let p = outgoing::receipt(&ctx, "copy", false).unwrap();
    assert_eq!((p.new_branch, p.total, p.new_commits, p.findings.len()), (true, 0, 0, 0));

    // Another push address is named, without the credentials in it.
    let elsewhere = format!("https://bob:{}@example.com/x.git", "s3cretpw");
    r.git(&["remote", "set-url", "--push", "origin", &elsewhere]);
    let p = outgoing::receipt(&ctx, "copy", false).unwrap();
    assert_eq!(p.url, "https://***@example.com/x.git");
    assert_eq!(p.fetch_url.as_deref(), Some(origin.as_str()));
}

#[test]
fn a_push_the_remote_would_refuse_is_told_before() {
    let r = TestRepo::new("push-behind").with_origin();
    someone_pushes(&r, "b.txt", "theirs");
    r.git(&["fetch", "-q"]);
    let p = outgoing::receipt(&ctx(&r), "main", false).unwrap();
    assert_eq!((p.total, subjects(&p.theirs)), (0, vec!["theirs"]));
    r.git(&["branch", "solo"]);
    assert!(outgoing::receipt(&ctx(&r), "solo", true).unwrap_err().contains("no upstream"));
}

fn accounts(r: &TestRepo, profiles: &[(&str, &str, &str)]) -> Accounts {
    let saved = Accounts::new(Db::app(&r.root.join("config")), Default::default());
    for (name, email, login) in profiles {
        let p = Profile {
            id: String::new(),
            label: name.to_string(),
            name: name.to_string(),
            email: email.to_string(),
            login: login.to_string(),
            host: "github.com".into(),
        };
        saved.save(p).unwrap();
    }
    saved
}

#[test]
fn an_ordinary_commit_has_an_empty_receipt() {
    let r = TestRepo::new("commit-plain");
    let nobody = accounts(&r, &[]);
    assert_eq!(receipt::check(&ctx(&r), &nobody).unwrap(), Default::default(), "nothing staged");
    r.write("src/build/plan.rs", &"line\n".repeat(50));
    r.write("a.txt", "two\n");
    r.git(&["add", "."]);
    assert_eq!(receipt::check(&ctx(&r), &nobody).unwrap(), Default::default());
    let known = accounts(&r, &[("Test", "test@example.invalid", "")]);
    assert_eq!(receipt::check(&ctx(&r), &known).unwrap().author, None);
}

#[test]
fn the_commit_receipt_says_what_is_off() {
    let r = TestRepo::new("commit-off");
    let body: String = (0..30).map(|i| format!("line {i}\n")).collect();
    r.write("eol.txt", &body);
    r.write("space.txt", &body);
    r.write("Readme.md", "hello\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "files"]);
    r.git(&["config", "core.ignorecase", "false"]);

    r.write("eol.txt", &body.replace('\n', "\r\n"));
    r.write("space.txt", &body.replace("line", "    line"));
    r.write("package.json", "{}\n");
    r.write("dist/app.js", "1\n");
    r.write("node_modules/x/index.js", "1\n");
    r.write("dump.sql", &"x\n".repeat(700_000));
    r.git(&["add", "."]);
    r.git(&["mv", "-f", "Readme.md", "README.md"]);
    let saved = accounts(&r, &[("Work", "work@example.com", "worker"), ("Home", "home@example.com", "")]);
    r.git(&["config", "credential.https://github.com.username", "worker"]);

    let c = receipt::check(&ctx(&r), &saved).unwrap();
    let author = c.author.unwrap();
    assert_eq!((author.email.as_str(), author.expected.unwrap().label.as_str()), ("test@example.invalid", "Work"));
    assert_eq!(c.line_endings, ["eol.txt"]);
    assert_eq!(c.whitespace, ["space.txt"]);
    assert_eq!(c.large.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["dump.sql"]);
    assert_eq!(c.generated, ["dist/app.js", "node_modules/x/index.js"]);
    assert_eq!(c.case_only.len(), 1);
    let k = &c.case_only[0];
    assert_eq!((k.from.as_str(), k.to.as_str(), k.both), ("Readme.md", "README.md", false));
}

#[test]
fn the_radar_lists_branches_that_touch_the_same_files() {
    let r = TestRepo::new("radar").with_origin();
    r.write("b.txt", &(0..40).map(|i| format!("{i}\n")).collect::<String>());
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "b"]);
    let on = |branch: &str, file: &str, text: &str| {
        r.git(&["switch", "-q", "-c", branch, "main"]);
        r.commit(file, text, branch);
    };
    let b = std::fs::read_to_string(r.dir.join("b.txt")).unwrap();
    on("clash", "a.txt", "clash\n");
    on("clean", "b.txt", &b.replace("\n39\n", "\nlast\n"));
    on("apart", "c.txt", "c\n");
    on("mate", "a.txt", "mate\n");
    r.git(&["push", "-q", "origin", "mate"]);
    on("work", "a.txt", "work\n");
    r.commit("b.txt", &b.replacen("0\n", "first\n", 1), "b too");
    r.git(&["push", "-q", "-u", "origin", "work"]);
    r.git(&["commit", "-q", "--amend", "-m", "b as well"]);
    r.git(&["branch", "-q", "-D", "mate"]);
    let refs = r.git(&["for-each-ref"]);

    let found = radar::scan(&ctx(&r)).unwrap();
    let mut got: Vec<_> = found
        .overlaps
        .iter()
        .map(|o| (o.branch.as_str(), o.remote, o.shared, o.conflicts.join(",")))
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            ("clash", false, 1, "a.txt".to_string()),
            ("clean", false, 1, String::new()),
            ("origin/mate", true, 1, "a.txt".to_string()),
        ],
        "its own copy on the remote, and branches with other files, are not listed"
    );
    assert_eq!(found.overlaps.last().unwrap().branch, "clean", "conflicts come first");
    assert_eq!((found.branch.as_str(), found.left_out), ("work", 0));
    assert_eq!(r.git(&["for-each-ref"]), refs);
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

/// A work tree with every kind of change.
fn messy(name: &str) -> TestRepo {
    let r = TestRepo::new(name);
    for f in ["mod.txt", "both.txt", "gone.txt", "old.txt", "keep.txt", "[x].txt", "x.txt", "back.txt"] {
        r.write(f, &format!("{f}\nsecond\nthird\n"));
    }
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "files"]);
    r.write("mod.txt", "changed\n");
    r.write("both.txt", "staged\n");
    r.git(&["add", "both.txt"]);
    r.write("both.txt", "staged and more\n");
    std::fs::remove_file(r.dir.join("gone.txt")).unwrap();
    r.git(&["mv", "old.txt", "new.txt"]);
    // Staged as deleted, and there again; staged as new, and gone.
    r.git(&["rm", "-q", "back.txt"]);
    r.write("back.txt", "back again\n");
    r.write("brief.txt", "brief\n");
    r.git(&["add", "brief.txt"]);
    std::fs::remove_file(r.dir.join("brief.txt")).unwrap();
    r.write("added.txt", "added\n");
    r.git(&["add", "added.txt"]);
    r.write("my notes/todo.txt", "todo\n");
    r.write("keep.txt", "kept change\n");
    r.git(&["add", "keep.txt"]);
    r.write("[x].txt", "bracket\n");
    r.write("x.txt", "not a match\n");
    r.write(".git/info/exclude", "ignored.txt\n");
    r.write("ignored.txt", "ignored\n");
    r.write("inner/file.txt", "inner\n");
    sh(&r.dir.join("inner"), &["init", "-q"]);
    sh(&r.dir.join("inner"), &["add", "."]);
    sh(&r.dir.join("inner"), &["commit", "-q", "-m", "inner"]);
    r
}

#[test]
fn a_discard_takes_what_its_preview_lists_and_nothing_else() {
    let r = messy("discard-some");
    let ctx = ctx(&r);
    let picked: Vec<String> = ["mod.txt", "both.txt", "gone.txt", "new.txt", "added.txt", "my notes/todo.txt", "[x].txt", "back.txt", "brief.txt"]
        .map(String::from)
        .to_vec();
    let p = discard::preview(&ctx, &picked).unwrap();
    let names = |l: &[crate::services::changes::FileStatus]| l.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
    assert_eq!(names(&p.untracked), ["back.txt", "my notes/todo.txt"]);
    assert_eq!(names(&p.tracked), ["[x].txt", "added.txt", "back.txt", "both.txt", "brief.txt", "gone.txt", "mod.txt", "new.txt"]);

    let stash = discard::discard(&ctx, &picked).unwrap();
    let left: Vec<_> = status(&ctx).unwrap().into_iter().map(|f| (f.path, f.staged)).collect();
    assert_eq!(std::fs::read_to_string(r.dir.join("back.txt")).unwrap(), "back.txt\nsecond\nthird\n");
    assert_eq!(
        left,
        [("inner/", "none"), ("keep.txt", "all"), ("x.txt", "none")].map(|(p, s)| (p.to_string(), s.to_string()))
    );
    assert!(r.dir.join("old.txt").exists() && !r.dir.join("my notes/todo.txt").exists());
    assert_eq!(std::fs::read_to_string(r.dir.join("ignored.txt")).unwrap(), "ignored\n");
    assert_eq!(r.git(&["stash", "list"]), "", "it does not clutter the stash list");
    assert_eq!(archive::list(&ctx, 30)[0].hash, stash.hash);

    // Taken back.
    sync::stash_restore(&ctx, &stash.hash, &stash.message, stash.branch.as_deref()).unwrap();
    sync::stash_apply(&ctx, &stash.hash, true).unwrap();
    let read = |f: &str| std::fs::read_to_string(r.dir.join(f)).unwrap();
    assert_eq!((read("both.txt"), read("my notes/todo.txt")), ("staged and more\n".into(), "todo\n".into()));
    assert_eq!(read("back.txt"), "back again\n");
    assert!(r.dir.join("new.txt").exists() && !r.dir.join("gone.txt").exists() && !r.dir.join("old.txt").exists());
}

#[test]
fn discarding_everything_leaves_ignored_files_and_inner_repositories() {
    let r = messy("discard-all");
    let ctx = ctx(&r);
    let p = discard::preview(&ctx, &[]).unwrap();
    assert_eq!(p.kept, ["inner/"]);
    assert!(discard::discard(&ctx, &[]).unwrap_err().contains("nothing to discard"));
    let all: Vec<String> = p.tracked.iter().chain(&p.untracked).map(|f| f.path.clone()).collect();
    discard::discard(&ctx, &all).unwrap();
    assert_eq!(r.git(&["status", "--porcelain"]), "?? inner/");
    assert!(r.dir.join("ignored.txt").exists() && r.dir.join("inner/file.txt").exists());
    assert!(discard::discard(&ctx, &all).unwrap_err().contains("no changes any more"));
}

#[test]
fn an_untracked_file_alone_can_be_discarded() {
    let r = TestRepo::new("discard-new");
    let ctx = ctx(&r);
    r.write("new.txt", "new\n");
    r.write("other.txt", "other\n");
    r.write("a.txt", "changed\n");
    discard::discard(&ctx, &["new.txt".into()]).unwrap();
    assert_eq!(r.git(&["status", "--porcelain"]), "M a.txt\n?? other.txt");
}
