//! Change IDs on real repositories: what each kind of rewrite does to them, by the app and by git.

use super::*;
use crate::commands::testing::TestRepo;
use crate::services::changes::engine::absorb;
use crate::services::rewrite::commits::{copy_commit, move_commit};
use crate::services::rewrite::redate;
use crate::services::rewrite::reshape::{self, Step};
use crate::services::rewrite::restore_version::{Wanted, check, restore};
use crate::services::undo::{redo_last, timeline, undo_last};

struct Repo {
    r: TestRepo,
    ctx: RepoCtx,
}

impl Repo {
    /// `main` with one commit; `work`, checked out, starts there. The timeline has begun.
    fn new(name: &str) -> Self {
        let r = TestRepo::new(&format!("versions-{name}"));
        r.git(&["switch", "-q", "-c", "work"]);
        let ctx = RepoCtx::open(r.path());
        timeline::list(&ctx);
        Self { r, ctx }
    }

    fn git(&self, args: &[&str]) -> String {
        self.r.git(args)
    }

    fn rev(&self, what: &str) -> String {
        self.git(&["rev-parse", what])
    }

    fn id(&self, what: &str) -> String {
        change_of(&self.ctx, &self.rev(what)).unwrap().id
    }

    /// `work` on `main`, reshaped; the steps by revision, action and message.
    fn reshape(&self, steps: &[(&str, &str, Option<&str>)]) {
        let steps: Vec<Step> = steps
            .iter()
            .map(|(what, action, message)| Step {
                hash: self.rev(what),
                action: action.to_string(),
                message: message.map(str::to_string),
            })
            .collect();
        let state = reshape::apply(&self.ctx, "work", "main", &steps, "Reshape work").unwrap();
        assert_eq!(state.kind, "none", "{state:?}");
    }

    fn history(&self, what: &str) -> History {
        history(&self.ctx, &self.rev(what)).unwrap()
    }

    /// The links of a change, as kind, direction and the other one's subject.
    fn links(&self, what: &str) -> Vec<(String, bool, String)> {
        self.history(what).links.into_iter().map(|l| (l.kind, l.came_from, l.subject)).collect()
    }
}

#[test]
fn an_id_never_looks_like_a_hash() {
    let id = first_id("0123456789abcdef0123456789abcdef01234567");
    assert_eq!(id, "zyxwvutsrqponmlkzyxwvutsrqponmlk");
}

#[test]
fn three_reshapes_keep_the_id_and_version_two_of_one_file_comes_back() {
    let r = Repo::new("reshape");
    r.r.write("feature.txt", "feature 1\n");
    r.r.write("feature.test.txt", "test 1\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "Add the feature"]);
    r.r.commit("other.txt", "other\n", "Something else");
    let id = r.id("HEAD~1");
    assert_eq!(id, first_id(&r.rev("HEAD~1")), "known from its hash alone");

    // Once by its message, once by its files (amended in a terminal), once by its place.
    r.reshape(&[("HEAD~1", "reword", Some("Add a feature")), ("HEAD", "pick", None)]);
    r.git(&["switch", "-q", "--detach", "HEAD~1"]);
    r.r.write("feature.test.txt", "test 2\n");
    r.git(&["commit", "-q", "-a", "--amend", "--no-edit"]);
    r.git(&["rebase", "-q", "--onto", "HEAD", "work~1", "work"]);
    let second = r.rev("HEAD~1");
    assert_eq!(r.id("HEAD~1"), id, "a rebase outside the app");
    r.r.write("feature.txt", "feature 3\n");
    r.r.write("feature.test.txt", "test 3\n");
    r.git(&["commit", "-q", "-a", "-m", "fix"]);
    r.reshape(&[("HEAD~1", "pick", None), ("HEAD~2", "pick", None), ("HEAD", "squash", None)]);

    let h = r.history("HEAD");
    assert_eq!(h.id, id);
    let subjects: Vec<&str> = h.versions.iter().map(|v| v.subject.as_str()).collect();
    assert_eq!(subjects, ["Add a feature", "Add a feature", "Add a feature", "Add the feature"]);
    let changed: Vec<(bool, bool)> = h.versions.iter().map(|v| (v.patch_changed, v.message_changed)).collect();
    assert_eq!(changed, [(true, false), (true, false), (false, true), (false, false)]);
    assert_eq!(h.versions[0].on, ["refs/heads/work"]);
    assert_eq!(h.versions[0].how, "Reshape work");
    assert!(h.versions[1].on.is_empty() && !h.versions[1].gone);
    assert_eq!(h.versions[1].hash, second);
    assert_eq!(h.links.len(), 1, "the fix went into it: {:?}", h.links);
    assert_eq!((h.links[0].kind.as_str(), h.links[0].subject.as_str()), ("squashed", "fix"));

    let text = difference(&r.ctx, &second, &h.versions[0].hash).unwrap().text;
    assert!(text.contains("test 3") && text.contains("feature 3"), "{text}");
    assert_eq!(difference(&r.ctx, &h.versions[0].hash, &h.versions[0].hash).unwrap().text, "");

    let now = r.rev("HEAD");
    let files = ["feature.test.txt".to_string()];
    let want = Wanted { now: &now, version: &second, files: &files };
    assert_eq!(check(&r.ctx, &want).unwrap().branch, "work");
    assert_eq!(r.rev("HEAD"), now, "looking moves nothing");
    restore(&r.ctx, &want, false).unwrap();
    assert_eq!(r.git(&["show", "HEAD:feature.test.txt"]), "test 2");
    assert_eq!(r.git(&["show", "HEAD:feature.txt"]), "feature 3");
    assert_eq!(std::fs::read_to_string(r.r.dir.join("feature.test.txt")).unwrap(), "test 2\n");
    assert_eq!(r.git(&["status", "--porcelain"]), "");
    let h = r.history("HEAD");
    assert_eq!((h.id, h.versions[0].number), (id, 5));
    assert!(h.versions[0].how.starts_with("Restore feature.test.txt from version 3"), "{}", h.versions[0].how);
    undo_last(&r.ctx).unwrap();
    assert_eq!(r.rev("HEAD"), now);
}

#[test]
fn undo_and_redo_go_between_versions_and_add_none() {
    let r = Repo::new("undo");
    r.r.commit("b.txt", "b\n", "before");
    r.reshape(&[("HEAD", "reword", Some("after"))]);
    let number = || {
        let c = change_of(&r.ctx, &r.rev("HEAD")).unwrap();
        (c.number, c.versions)
    };
    assert_eq!(number(), (2, 2));
    undo_last(&r.ctx).unwrap();
    assert_eq!(number(), (1, 2));
    redo_last(&r.ctx).unwrap();
    assert_eq!(number(), (2, 2));
    // From the first version again: the second one is on no branch, so nothing diverged.
    undo_last(&r.ctx).unwrap();
    r.git(&["commit", "-q", "--amend", "-m", "another way"]);
    let c = change_of(&r.ctx, &r.rev("HEAD")).unwrap();
    assert_eq!((c.number, c.versions, c.diverged), (3, 3, false));
    let h = r.history("HEAD");
    assert_eq!(h.versions[0].from.as_deref(), Some(h.versions[2].hash.as_str()));
}

#[test]
fn a_split_gives_the_parts_ids_of_their_own_linked_to_the_whole() {
    let r = Repo::new("split");
    r.r.write("one.txt", "a whole line\n");
    r.r.write("two.txt", "another whole line\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "both"]);
    r.r.commit("after.txt", "after\n", "after");
    let (whole, after) = (r.id("HEAD~1"), r.id("HEAD"));
    let steps = [("HEAD~1", "split"), ("HEAD", "pick")];
    let steps: Vec<Step> =
        steps.iter().map(|(h, a)| Step { hash: r.rev(h), action: a.to_string(), message: None }).collect();
    let state = reshape::apply(&r.ctx, "work", "main", &steps, "Split").unwrap();
    assert!(state.split.is_some());
    // The second part keeps the message, as the app offers it.
    for (file, message) in [("one.txt", "one"), ("two.txt", "both")] {
        r.git(&["add", file]);
        r.git(&["commit", "-q", "-m", message]);
    }
    reshape::continue_op(&r.ctx).unwrap();
    assert_eq!(r.id("HEAD"), after, "the commit after it is the same change");
    let (one, two) = (r.id("HEAD~2"), r.id("HEAD~1"));
    assert!(one != whole && two != whole && one != two);
    for part in ["HEAD~2", "HEAD~1"] {
        assert_eq!(r.links(part), [("split".to_string(), true, "both".to_string())]);
    }
    undo_last(&r.ctx).unwrap();
    assert_eq!(r.id("HEAD~1"), whole);
    assert_eq!(r.links("HEAD~1").len(), 2);
}

#[test]
fn a_part_that_kept_the_date_is_still_a_part() {
    let r = Repo::new("split-date");
    r.r.write("one.txt", "a whole line\n");
    r.r.write("two.txt", "another whole line\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "--date=2024-01-01T00:00:00Z", "-m", "both"]);
    let (whole, old) = (r.id("HEAD"), r.rev("HEAD"));
    r.git(&["reset", "-q", "--soft", "main"]);
    r.git(&["reset", "-q", "two.txt"]);
    r.git(&["commit", "-q", "-C", &old]);
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "the rest"]);
    let ids = [r.id("HEAD"), r.id("HEAD~1")];
    assert!(!ids.contains(&whole), "{ids:?} {whole}");
    assert_eq!(r.links("HEAD"), [("split".to_string(), true, "both".to_string())]);
}

#[test]
fn a_copy_forks_the_id_or_keeps_it() {
    let r = Repo::new("copy");
    let fix = r.r.commit("fix.txt", "fix\n", "fix");
    r.git(&["branch", "release", "main"]);
    r.git(&["branch", "old", "main"]);
    // On another base, else the copy could be the very same commit.
    for branch in ["release", "old"] {
        r.git(&["switch", "-q", branch]);
        r.r.commit(&format!("{branch}.txt"), "base\n", branch);
    }
    copy_commit(&r.ctx, &fix, "release", false).unwrap();
    assert_ne!(r.id("release"), r.id("work"));
    assert_eq!(r.links("release"), [("copied".to_string(), true, "fix".to_string())]);

    // Onto the checked-out branch, where git makes the copy.
    copy_commit(&r.ctx, &fix, "old", true).unwrap();
    assert_eq!(r.id("old"), r.id("work"));
    assert!(!change_of(&r.ctx, &fix).unwrap().diverged, "the copy came from the other one");
    assert_eq!(diverged(&r.ctx).unwrap(), Vec::<String>::new());

    // Both go on by themselves: two versions, side by side.
    r.git(&["commit", "-q", "--amend", "-m", "fix for old"]);
    timeline::list(&r.ctx);
    r.git(&["switch", "-q", "work"]);
    r.git(&["commit", "-q", "--amend", "-m", "fix for all"]);
    let h = r.history("work");
    let ends: Vec<(&str, &str)> =
        h.versions.iter().filter(|v| v.diverged).map(|v| (v.subject.as_str(), v.on[0].as_str())).collect();
    assert_eq!(ends, [("fix for all", "refs/heads/work"), ("fix for old", "refs/heads/old")]);
    let mut both = diverged(&r.ctx).unwrap();
    both.sort();
    let mut tips = [r.rev("work"), r.rev("old")];
    tips.sort();
    assert_eq!(both, tips);
}

#[test]
fn moving_redating_and_new_authors_keep_the_id() {
    let r = Repo::new("move");
    r.git(&["branch", "other"]);
    r.git(&["switch", "-q", "other"]);
    r.r.commit("other.txt", "other\n", "other");
    r.git(&["switch", "-q", "work"]);
    r.r.commit("b.txt", "b\n", "b");
    r.r.commit("c.txt", "c\n", "c");
    let (b, c) = (r.id("HEAD~1"), r.id("HEAD"));
    move_commit(&r.ctx, &r.rev("HEAD~1"), "other").unwrap();
    assert_eq!((r.id("other"), r.id("work")), (b.clone(), c.clone()));
    assert!(r.links("other").is_empty(), "moved, not copied");
    let dates = [redate::NewDate { hash: r.rev("work"), time: 1_800_000_000 - 200_000_000, offset: 0 }];
    // `main` has no date before that.
    r.git(&["update-ref", "refs/remotes/origin/none", "main"]);
    let redated = redate::apply(&r.ctx, "work", &dates);
    if redated.is_ok() {
        assert_eq!(r.id("work"), c);
    }
    r.git(&["commit", "-q", "--amend", "--reset-author", "--date=2025-05-05T05:05:05Z", "-m", "c again"]);
    assert_eq!(r.id("work"), c);
}

#[test]
fn every_amend_in_a_terminal_is_a_version_also_while_the_app_was_closed() {
    let r = Repo::new("closed");
    r.r.commit("b.txt", "one line\n", "first try");
    let first = r.rev("HEAD");
    for (text, message) in [("two lines\n", "second try"), ("three lines\n", "third try")] {
        r.r.write("b.txt", text);
        r.git(&["commit", "-q", "-a", "--amend", "-m", message]);
    }
    let h = r.history("HEAD");
    let subjects: Vec<&str> = h.versions.iter().map(|v| v.subject.as_str()).collect();
    assert_eq!(subjects, ["third try", "second try", "first try"]);
    assert_eq!(h.id, first_id(&first));
    assert!(h.versions[0].how.starts_with("commit (amend)"), "{}", h.versions[0].how);
}

#[test]
fn a_dropped_commit_and_a_new_one_are_not_the_same_change() {
    let r = Repo::new("dropped");
    r.r.commit("b.txt", "b\n", "b");
    let dropped = r.id("HEAD");
    r.git(&["reset", "-q", "--hard", "main"]);
    // Written at another time: the same author and second is what tells a reworded commit.
    r.r.write("c.txt", "c\n");
    r.git(&["add", "c.txt"]);
    r.git(&["commit", "-q", "--date=2026-01-02T03:04:05Z", "-m", "c"]);
    let c = change_of(&r.ctx, &r.rev("HEAD")).unwrap();
    assert_ne!(c.id, dropped);
    assert_eq!((c.versions, c.linked), (1, false));
}

#[test]
fn a_rewritten_branch_on_the_remote_diverges_from_the_one_here() {
    let r = Repo::new("remote");
    r.r.commit("b.txt", "b\n", "shared");
    r.git(&["update-ref", "refs/remotes/origin/work", "HEAD"]);
    let id = r.id("HEAD");
    // Someone else's amend arrives by a fetch.
    let theirs = r.git(&["commit-tree", "HEAD^{tree}", "-p", "main", "-m", "theirs"]);
    r.git(&["update-ref", "refs/remotes/origin/work", &theirs]);
    timeline::list(&r.ctx);
    let c = change_of(&r.ctx, &theirs).unwrap();
    assert_eq!((c.id.as_str(), c.diverged), (id.as_str(), false), "ours is what theirs came from");
    r.git(&["commit", "-q", "--amend", "-m", "ours"]);
    assert!(change_of(&r.ctx, &r.rev("HEAD")).unwrap().diverged);
    assert_eq!(diverged(&r.ctx).unwrap().len(), 2);
}

#[test]
fn a_restore_that_conflicts_or_is_pushed_changes_nothing() {
    let r = Repo::new("refuse");
    r.r.commit("b.txt", "one\n", "b");
    let first = r.rev("HEAD");
    r.r.write("b.txt", "two\n");
    r.git(&["commit", "-q", "-a", "--amend", "--no-edit"]);
    timeline::list(&r.ctx);
    let now = r.rev("HEAD");
    r.git(&["update-ref", "refs/remotes/origin/work", "HEAD"]);
    let want = Wanted { now: &now, version: &first, files: &[] };
    assert_eq!(check(&r.ctx, &want).unwrap().pushed, 1);
    assert!(restore(&r.ctx, &want, false).unwrap_err().contains("force push"));
    let later = r.r.commit("b.txt", "three\n", "later");
    let refusal = check(&r.ctx, &want).unwrap().refusal.unwrap();
    assert!(refusal.contains("later") && refusal.contains("b.txt"), "{refusal}");
    assert!(restore(&r.ctx, &want, true).is_err());
    assert_eq!(r.rev("HEAD"), later);
    r.git(&["reset", "-q", "--hard", "HEAD~1"]);
    restore(&r.ctx, &want, true).unwrap();
    assert_eq!(r.rev("HEAD"), first, "on the same base it is that very commit again");
    assert!(check(&r.ctx, &Wanted { now: &first, version: &first, files: &[] }).unwrap().refusal.is_some());
}

#[test]
fn worktrees_share_the_ids_and_ordinary_commits_need_no_rows() {
    let r = Repo::new("rows");
    for i in 0..3 {
        r.r.commit("b.txt", &format!("{i}\n"), &format!("commit {i}"));
    }
    timeline::list(&r.ctx);
    let rows = || -> i64 {
        table(&r.ctx).db.read(|c| Ok(c.query_row("SELECT count(*) FROM change_version", [], |r| r.get(0))?)).unwrap()
    };
    assert_eq!(rows(), 0);
    r.git(&["commit", "-q", "--amend", "-m", "amended"]);
    let id = r.id("HEAD");
    assert_eq!(rows(), 2);
    let folder = r.r.root.join("linked");
    r.git(&["worktree", "add", "-q", &folder.to_string_lossy(), "HEAD", "-b", "linked"]);
    let there = r.ctx.at(&folder);
    assert_eq!(change_of(&there, &r.rev("HEAD")).unwrap().id, id);
}

#[test]
fn an_absorb_makes_the_next_version_of_every_commit_it_rewrites() {
    let r = Repo::new("absorb");
    for name in ["a", "b", "c"] {
        r.r.commit(&format!("{name}.txt"), &format!("{name}\n"), name);
    }
    let whats = ["work~2", "work~1", "work"];
    let (hashes, ids) = (whats.map(|w| r.rev(w)), whats.map(|w| r.id(w)));
    r.r.write("b.txt", "b, fixed\n");
    r.git(&["add", "b.txt"]);
    let p = absorb::plan(&r.ctx, absorb::Allow::default()).unwrap();
    let into_b = absorb::Group { commit: hashes[1].clone(), units: p.units.iter().map(|u| u.id.clone()).collect() };
    absorb::apply(&r.ctx, &p.head, &[into_b], absorb::Allow::default()).unwrap();
    assert_eq!(r.git(&["show", "work~1:b.txt"]), "b, fixed");
    assert_eq!(whats.map(|w| r.id(w)), ids);
    assert_eq!(whats.map(|w| r.history(w).versions.len()), [1, 2, 2]);
    assert!(whats.iter().all(|w| r.links(w).is_empty()), "rewritten, not copied");
    // Only the commit that took the fix has another patch.
    assert_eq!(["work~1", "work"].map(|w| r.history(w).versions[0].patch_changed), [true, false]);

    undo_last(&r.ctx).unwrap();
    assert_eq!(whats.map(|w| r.rev(w)), hashes);
    assert_eq!(whats.map(|w| r.id(w)), ids);
}
