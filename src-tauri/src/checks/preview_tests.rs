//! The previews of M42 against real repositories: the push receipt, the commit receipt and the conflict radar.

use crate::checks::test_git::sh;
use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::RepoCtx;
use crate::core::store::Db;
use crate::services::accounts::{Accounts, Profile};
use crate::services::changes::receipt;
use crate::services::forge::outgoing;
use crate::services::rewrite::radar;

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
    sh(&other, &["commit", "-q", "-m", message]);
    sh(&other, &["push", "-q", "origin", "HEAD:main"]);
}

fn subjects(list: &[outgoing::OutCommit]) -> Vec<&str> {
    list.iter().map(|c| c.subject.as_str()).collect()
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
