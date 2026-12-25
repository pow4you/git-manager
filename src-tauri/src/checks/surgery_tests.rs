//! History surgery (M49) against real repositories: absorbing what is staged into earlier commits,
//! and conflicts resolved from a recording.

use crate::checks::test_git::sh;
use crate::commands::testing::TestRepo;
use crate::core::repo_ctx::RepoCtx;
use crate::services::changes::engine::absorb::{self, Allow, Group, Plan, Stop};
use crate::services::rewrite::{merge, patches, recordings, reshape};
use crate::services::undo;

fn ctx(r: &TestRepo) -> RepoCtx {
    RepoCtx::open(&r.dir)
}

/// A file with a numbered function per name, each returning its number.
fn functions(list: &[(&str, u32)]) -> String {
    list.iter().map(|(n, v)| format!("export function {n}() {{\n  const value = {v};\n  return value;\n}}\n\n")).collect()
}

/// `main` with one commit, and `work` on top of it with five, one per function in `a.ts`, but for
/// the fourth, which adds `notes.ts`.
fn five(name: &str) -> (TestRepo, Vec<String>) {
    let r = TestRepo::new(name);
    r.git(&["switch", "-q", "-c", "work"]);
    let one = [("first", 1)];
    let two = [("first", 1), ("second", 2)];
    let three = [("first", 1), ("second", 2), ("third", 3)];
    let five = [("first", 1), ("second", 2), ("third", 3), ("fifth", 5)];
    let commits = vec![
        r.commit("a.ts", &functions(&one), "add first"),
        r.commit("a.ts", &functions(&two), "add second"),
        r.commit("a.ts", &functions(&three), "add third"),
        r.commit("notes.ts", "export const notes = [];\n", "add notes"),
        r.commit("a.ts", &functions(&five), "add fifth"),
    ];
    (r, commits)
}

/// The plan's groups, as the dialog sends them back.
fn groups(p: &Plan) -> Vec<Group> {
    let into = |c: &str| p.units.iter().zip(&p.targets).filter(|(_, t)| t.as_deref() == Some(c)).map(|(u, _)| u.id.clone()).collect();
    p.commits.iter().map(|c| Group { commit: c.hash.clone(), units: into(&c.hash) }).collect()
}

/// Each block's file and symbol, the subject of the commit it goes into, and the reason.
fn placed(p: &Plan) -> Vec<(String, Option<String>, String)> {
    let subject = |h: &String| p.commits.iter().find(|c| c.hash == *h).unwrap().subject.clone();
    let mut out: Vec<_> = (p.units.iter().zip(&p.targets))
        .map(|(u, t)| (format!("{} {}", u.path, u.symbol), t.as_ref().map(subject), u.reason.clone()))
        .collect();
    out.sort();
    out
}

fn target_of<'a>(all: &'a [(String, Option<String>, String)], what: &str) -> (Option<&'a str>, &'a str) {
    let (_, t, why) = all.iter().find(|(n, _, _)| n == what).unwrap_or_else(|| panic!("no {what} in {all:?}"));
    (t.as_deref(), why)
}

#[test]
fn a_fix_goes_into_the_middle_of_a_branch_and_one_undo_brings_everything_back() {
    let (r, old) = five("absorb-1");
    let ctx = ctx(&r);
    let fixed = functions(&[("first", 1), ("second", 22), ("third", 3), ("fifth", 5)]);
    r.write("a.ts", &fixed);
    r.git(&["add", "a.ts"]);
    // Something that is not staged stays out of it.
    r.write("a.txt", "one\nnot staged\n");
    let (index, status) = (r.git(&["write-tree"]), r.git(&["status", "--porcelain"]));
    // What committing it on top would give.
    let on_top = index.clone();

    let p = absorb::plan(&ctx, Allow::default()).unwrap();
    assert_eq!((p.branch.as_str(), p.commits.len()), ("work", 5));
    assert!(p.stopped.is_none());
    let all = placed(&p);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(target_of(&all, "a.ts second"), (Some("add second"), "Changes lines it wrote."));

    let check = absorb::check(&ctx, &p.head, &groups(&p), Allow::default()).unwrap();
    assert!(check.conflict.is_none());
    let rewritten: Vec<&str> = check.receipt.commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(rewritten, ["add second", "add third", "add notes", "add fifth"]);
    assert_eq!((check.receipt.onto_subject.as_str(), check.receipt.pushed), ("add first", 0));
    assert_eq!(r.git(&["rev-parse", "work"]), old[4], "checking moves nothing");

    let said = absorb::apply(&ctx, &p.head, &groups(&p), Allow::default()).unwrap();
    assert_eq!(said, "Absorbed 1 change into 1 commit.");
    assert_eq!(r.git(&["rev-parse", "work^{tree}"]), on_top);
    assert_eq!(r.git(&["log", "--format=%s", "main..work"]), "add fifth\nadd notes\nadd third\nadd second\nadd first");
    assert!(r.git(&["show", "work~3:a.ts"]).contains("value = 22"));
    assert_eq!(r.git(&["rev-parse", "work~4"]), old[0], "the commits before it stay");
    assert_eq!((r.git(&["write-tree"]), r.git(&["status", "--porcelain"])), (on_top, "M a.txt".into()));
    // The patches can be compared: only the one that took the fix is different.
    let changed = patches::changes(&ctx).unwrap().pairs;
    let real: Vec<&str> = changed.iter().filter(|p| p.change == patches::Change::Changed).map(|p| p.subject.as_str()).collect();
    assert_eq!(real, ["add second"], "{changed:?}");

    let new = r.git(&["rev-parse", "work"]);
    undo::undo_last(&ctx).unwrap();
    assert_eq!(r.git(&["rev-parse", "work"]), old[4]);
    assert_eq!((r.git(&["write-tree"]), r.git(&["status", "--porcelain"])), (index, status));
    undo::redo_last(&ctx).unwrap();
    assert_eq!((r.git(&["rev-parse", "work"]), r.git(&["status", "--porcelain"])), (new, "M a.txt".into()));
}

#[test]
fn every_block_goes_to_a_commit_of_its_own_or_stays_staged_with_a_reason() {
    let (r, _) = five("absorb-2");
    let ctx = ctx(&r);
    let text = functions(&[("first", 11), ("second", 2), ("third", 3), ("fifth", 55)]);
    r.write("a.ts", &text);
    r.write("a.txt", "changed\n");
    r.write("b.ts", "import { third } from './a';\n\nexport const twice = third() * 2;\n");
    r.git(&["add", "."]);
    let p = absorb::plan(&ctx, Allow::default()).unwrap();
    let all = placed(&p);
    assert_eq!(target_of(&all, "a.ts first").0, Some("add first"));
    assert_eq!(target_of(&all, "a.ts fifth").0, Some("add fifth"));
    let (at, why) = target_of(&all, "a.txt top level");
    assert_eq!((at, why), (None, "No commit here changed these lines or anything they need."));
    let twice = all.iter().find(|(n, _, _)| n.starts_with("b.ts")).unwrap();
    assert_eq!((twice.1.as_deref(), twice.2.as_str()), (Some("add third"), "Uses third, which it adds."), "{all:?}");

    let index = r.git(&["write-tree"]);
    let said = absorb::apply(&ctx, &p.head, &groups(&p), Allow::default()).unwrap();
    assert!(said.ends_with("into 3 commits. 1 change is still staged."), "{said}");
    assert_eq!(r.git(&["write-tree"]), index);
    assert_eq!(r.git(&["status", "--porcelain"]), "M  a.txt");
    assert!(r.git(&["ls-tree", "--name-only", "work~2"]).contains("b.ts"));
    assert!(!r.git(&["ls-tree", "--name-only", "work~3"]).contains("b.ts"));
}

#[test]
fn a_helper_goes_along_with_the_change_that_needs_it() {
    let (r, _) = five("absorb-3");
    let ctx = ctx(&r);
    let text = functions(&[("first", 1), ("second", 2), ("third", 3), ("fifth", 5)]);
    let text = text.replace("const value = 2;", "const value = doubled(1);");
    r.write("a.ts", &format!("import {{ doubled }} from './math';\n\n{text}"));
    r.write("math.ts", "export function doubled(n: number) {\n  return n * 2;\n}\n");
    r.git(&["add", "."]);
    let p = absorb::plan(&ctx, Allow::default()).unwrap();
    let all = placed(&p);
    assert!(all.iter().all(|(_, at, _)| at.as_deref() == Some("add second")), "{all:?}");
    absorb::apply(&ctx, &p.head, &groups(&p), Allow::default()).unwrap();
    assert!(r.git(&["ls-tree", "--name-only", "work~3"]).contains("math.ts"));
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_block_dragged_before_the_lines_it_changes_is_named_and_nothing_moves() {
    let (r, old) = five("absorb-4");
    let ctx = ctx(&r);
    r.write("a.ts", &functions(&[("first", 1), ("second", 2), ("third", 33), ("fifth", 5)]));
    r.git(&["add", "."]);
    let p = absorb::plan(&ctx, Allow::default()).unwrap();
    let early = vec![Group { commit: old[0].clone(), units: vec![p.units[0].id.clone()] }];
    let conflict = absorb::check(&ctx, &p.head, &early, Allow::default()).unwrap().conflict.unwrap();
    assert_eq!((conflict.subject.as_str(), conflict.files), ("add first", vec!["a.ts".to_string()]));
    let refused = absorb::apply(&ctx, &p.head, &early, Allow::default()).unwrap_err();
    assert!(refused.contains("conflicts in a.ts"), "{refused}");
    // A later one works.
    let late = vec![Group { commit: old[3].clone(), units: vec![p.units[0].id.clone()] }];
    assert!(absorb::check(&ctx, &p.head, &late, Allow::default()).unwrap().conflict.is_none());
    assert_eq!(r.git(&["rev-parse", "work"]), old[4]);

    // The plan is for one tip and one set of changes.
    r.write("a.ts", &functions(&[("first", 1), ("second", 2), ("third", 34), ("fifth", 5)]));
    r.git(&["add", "."]);
    assert!(absorb::apply(&ctx, &p.head, &late, Allow::default()).unwrap_err().contains("changed since"));
    r.git(&["commit", "-q", "-m", "on top"]);
    r.write("a.txt", "more\n");
    r.git(&["add", "."]);
    assert!(absorb::apply(&ctx, &p.head, &late, Allow::default()).unwrap_err().contains("has moved"));
}

#[test]
fn pushed_commits_are_refused_unless_allowed() {
    let r = TestRepo::new("absorb-pushed").with_origin();
    let ctx = ctx(&r);
    let pushed = r.commit("a.ts", &functions(&[("first", 1)]), "pushed");
    r.git(&["push", "-q"]);
    r.commit("b.ts", "export const b = 1;\n", "local");
    r.write("a.ts", &functions(&[("first", 2)]));
    r.git(&["add", "."]);
    let p = absorb::plan(&ctx, Allow::default()).unwrap();
    assert_eq!(p.commits.len(), 1);
    let stopped = p.stopped.as_ref().unwrap();
    assert_eq!((stopped.why, stopped.at.subject.as_str()), (Stop::Pushed, "pushed"));
    assert_eq!(target_of(&placed(&p), "a.ts first"), (None, "Belongs in \"pushed\", which is already pushed."));
    let into = vec![Group { commit: pushed.clone(), units: vec![p.units[0].id.clone()] }];
    assert!(absorb::apply(&ctx, &p.head, &into, Allow::default()).unwrap_err().contains("cannot take changes"));

    let allow = Allow { pushed: true, ..Allow::default() };
    let p = absorb::plan(&ctx, allow).unwrap();
    assert_eq!(target_of(&placed(&p), "a.ts first").0, Some("pushed"));
    assert_eq!(absorb::check(&ctx, &p.head, &groups(&p), allow).unwrap().receipt.pushed, 1);
    absorb::apply(&ctx, &p.head, &groups(&p), allow).unwrap();
    assert!(r.git(&["show", "HEAD~1:a.ts"]).contains("value = 2"));
}

#[test]
fn it_stops_at_merges_and_other_authors_unless_allowed() {
    let r = TestRepo::new("absorb-stops");
    let ctx = ctx(&r);
    r.git(&["switch", "-q", "-c", "work"]);
    r.commit("a.ts", &functions(&[("first", 1)]), "mine");
    r.git(&["switch", "-q", "-c", "side", "main"]);
    r.commit("side.ts", "export const side = 1;\n", "side");
    r.git(&["switch", "-q", "work"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    r.write("theirs.ts", "export const theirs = 1;\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-q", "-m", "theirs", "--author", "Someone <someone@example.invalid>"]);
    r.commit("last.ts", "export const last = 1;\n", "last");
    r.write("a.ts", &functions(&[("first", 2)]));
    r.write("side.ts", "export const side = 2;\n");
    r.git(&["add", "."]);

    let stop = |allow| {
        let p = absorb::plan(&ctx, allow).unwrap();
        (p.commits.len(), p.stopped.as_ref().map(|s| s.why), placed(&p))
    };
    let (n, why, all) = stop(Allow::default());
    assert_eq!((n, why), (1, Some(Stop::Author)));
    assert_eq!(target_of(&all, "a.ts first"), (None, "Belongs in \"mine\", before the commit by someone else \"theirs\"."));
    let (n, why, _) = stop(Allow { authors: true, ..Allow::default() });
    assert_eq!((n, why), (2, Some(Stop::Merge)));

    let allow = Allow { authors: true, merges: true, pushed: false };
    let p = absorb::plan(&ctx, allow).unwrap();
    assert!(p.stopped.is_none());
    let all = placed(&p);
    assert_eq!(target_of(&all, "a.ts first").0, Some("mine"));
    let (at, why) = target_of(&all, "side.ts side");
    assert_eq!((at, why), (None, "Belongs in the merge \"Merge side\", which takes no changes."), "{all:?}");
    let side = r.git(&["rev-parse", "side"]);
    absorb::apply(&ctx, &p.head, &groups(&p), allow).unwrap();
    assert_eq!(r.git(&["log", "--first-parent", "--format=%s", "main..work"]), "last\ntheirs\nMerge side\nmine");
    assert_eq!(r.git(&["rev-parse", "work~2^2"]), side, "the merge keeps what it merged");
    assert_eq!(r.git(&["log", "-1", "--format=%an", "work~1"]), "Someone");
    assert_eq!(r.git(&["status", "--porcelain"]), "M  side.ts");
}

#[test]
fn the_first_commit_of_a_repository_takes_changes_too() {
    let r = TestRepo::new("absorb-root");
    let ctx = ctx(&r);
    r.commit("b.txt", "two\n", "second");
    r.write("a.txt", "won\n");
    assert!(absorb::plan(&ctx, Allow::default()).unwrap_err().contains("Stage"));
    r.git(&["add", "."]);
    let p = absorb::plan(&ctx, Allow::default()).unwrap();
    assert_eq!(target_of(&placed(&p), "a.txt top level").0, Some("first"));
    absorb::check(&ctx, &p.head, &groups(&p), Allow::default()).unwrap();
    absorb::apply(&ctx, &p.head, &groups(&p), Allow::default()).unwrap();
    assert_eq!((r.git(&["show", "HEAD~1:a.txt"]), r.git(&["status", "--porcelain"])), ("won".into(), String::new()));
    undo::undo_last(&ctx).unwrap();
    assert_eq!(r.git(&["status", "--porcelain"]), "M  a.txt");
}

// ---------------------------------------------------------------------------------------------
// Recorded conflict resolutions

/// `main` and `side` change the same line of `f.txt` and of `g.txt`; `main` is checked out.
fn two_sides(name: &str) -> TestRepo {
    let r = TestRepo::new(name);
    for (branch, word) in [("", "base"), ("side", "side"), ("main", "main")] {
        match branch {
            "side" => drop(r.git(&["switch", "-q", "-c", "side"])),
            "main" => drop(r.git(&["switch", "-q", "main"])),
            _ => {}
        }
        r.write("f.txt", &format!("top\n{word}\nend\n"));
        r.write("g.txt", &format!("over\n{word} g\nunder\n"));
        r.git(&["add", "."]);
        r.git(&["commit", "-q", "-m", &format!("{word} changes both")]);
    }
    r
}

/// Merge side into main, resolve both files by hand and continue; then take the merge back.
fn resolve_once(r: &TestRepo, ctx: &RepoCtx) {
    let s = merge::merge(ctx, "side", "main", "Merge side").unwrap();
    assert_eq!((s.conflicted.len(), s.recorded.len()), (2, 0), "{s:?}");
    r.write("f.txt", "top\nboth\nend\n");
    r.write("g.txt", "over\nboth g\nunder\n");
    r.git(&["add", "."]);
    let s = reshape::continue_op(ctx).unwrap();
    assert_eq!(s.kind, "none");
    undo::undo_last(ctx).unwrap();
}

#[test]
fn a_conflict_resolved_before_is_resolved_again_and_can_be_undone_per_file() {
    let r = two_sides("rerere-5");
    let ctx = ctx(&r);
    resolve_once(&r, &ctx);
    let list = recordings::list(&ctx).unwrap();
    assert_eq!(list.iter().filter_map(|k| k.path.as_deref()).collect::<Vec<_>>(), ["f.txt", "g.txt"], "{list:?}");
    assert!(list[0].diff.iter().any(|l| l == "+both") && list[0].diff.iter().any(|l| l == "-main"), "{list:?}");
    assert_eq!(sh(&r.dir, &["config", "--local", "--get-regexp", "^(rerere|user.name)"]), "user.name Test");

    let s = merge::merge(&ctx, "side", "main", "Merge side").unwrap();
    // Still in conflict for git, so that it is looked at.
    assert_eq!(s.conflicted, ["f.txt", "g.txt"]);
    let found: Vec<(&str, bool)> = s.recorded.iter().map(|k| (k.path.as_str(), k.edited)).collect();
    assert_eq!(found, [("f.txt", false), ("g.txt", false)]);
    assert_eq!(s.recorded[0].recorded, list[0].recorded);
    let text = |f: &str| std::fs::read_to_string(r.dir.join(f)).unwrap();
    assert_eq!(text("f.txt"), "top\nboth\nend\n");

    // Ticked, it still says where it came from and can still be undone.
    r.git(&["add", "f.txt"]);
    let s = reshape::state(&ctx).unwrap();
    assert_eq!((s.conflicted.len(), s.recorded.len()), (1, 2), "{s:?}");
    let s = recordings::undo(&ctx, "f.txt").unwrap();
    assert_eq!(s.conflicted, ["f.txt", "g.txt"]);
    assert_eq!(s.recorded.iter().map(|k| k.path.as_str()).collect::<Vec<_>>(), ["g.txt"]);
    assert!(text("f.txt").contains("<<<<<<<"), "{}", text("f.txt"));
    assert_eq!(text("g.txt"), "over\nboth g\nunder\n");
    assert!(recordings::undo(&ctx, "f.txt").is_err());

    // Resolved another way, that is what is remembered.
    r.write("f.txt", "top\nother\nend\n");
    r.write("g.txt", "over\nboth g\nunder\nand more\n");
    assert!(reshape::state(&ctx).unwrap().recorded[0].edited);
    r.git(&["add", "."]);
    let s = reshape::state(&ctx).unwrap();
    assert_eq!(s.recorded.iter().map(|k| k.path.as_str()).collect::<Vec<_>>(), ["g.txt"], "resolved by hand is no recording");
    reshape::continue_op(&ctx).unwrap();
    undo::undo_last(&ctx).unwrap();
    merge::merge(&ctx, "side", "main", "Merge side").unwrap();
    assert_eq!(text("f.txt"), "top\nother\nend\n");
    reshape::abort_op(&ctx).unwrap();
    assert!(reshape::state(&ctx).unwrap().recorded.is_empty());
}

#[test]
fn a_rebase_step_says_what_was_resolved_from_a_recording() {
    let r = two_sides("rerere-6");
    let ctx = ctx(&r);
    // The same two sides, met by a rebase of side instead of the merge.
    resolve_once(&r, &ctx);
    r.git(&["switch", "-q", "side"]);
    let plan = reshape::load_plan(&ctx, Some("HEAD"), 0).unwrap();
    assert_eq!(plan.commits.len(), 1);
    let main = r.git(&["rev-parse", "main"]);
    crate::services::sync::update_from(&ctx, "main", "rebase").unwrap();
    let s = reshape::state(&ctx).unwrap();
    assert_eq!((s.kind.as_str(), s.recorded.len()), ("rebase", 2), "{s:?}");
    r.git(&["add", "."]);
    let s = reshape::continue_op(&ctx).unwrap();
    assert_eq!((s.kind.as_str(), s.recorded.len()), ("none", 0));
    assert_eq!(r.git(&["rev-parse", "side~1"]), main);
    assert_eq!(r.git(&["show", "side:f.txt"]), "top\nboth\nend");
}

#[test]
fn recordings_can_be_deleted() {
    let r = two_sides("rerere-7");
    let ctx = ctx(&r);
    assert!(recordings::list(&ctx).unwrap().is_empty());
    recordings::forget(&ctx, &["none".into()]).unwrap();
    resolve_once(&r, &ctx);
    let list = recordings::list(&ctx).unwrap();
    recordings::forget(&ctx, std::slice::from_ref(&list[0].id)).unwrap();
    let left = recordings::list(&ctx).unwrap();
    assert_eq!(left.iter().filter_map(|k| k.path.as_deref()).collect::<Vec<_>>(), ["g.txt"]);
    // From another worktree the same ones are there.
    let other = r.root.join("other");
    r.git(&["worktree", "add", "-q", "--detach", &other.to_string_lossy()]);
    assert_eq!(recordings::list(&ctx.at(&other)).unwrap(), left);

    let s = merge::merge(&ctx, "side", "main", "Merge side").unwrap();
    assert_eq!(s.recorded.iter().map(|k| k.path.as_str()).collect::<Vec<_>>(), ["g.txt"]);
}
