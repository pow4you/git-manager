//! The previews of M42 against real repositories: the push receipt.

use crate::checks::test_git::sh;
use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::outgoing;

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
