//! How far along the work of something the user clicked is.
//!
//! A context made with [`RepoCtx::telling`](crate::core::repo_ctx::RepoCtx::telling) says so:
//! fetches, pushes and rebases by themselves, from what git prints about its progress, and work in
//! several steps through [`RepoCtx::tell`](crate::core::repo_ctx::RepoCtx::tell). Only what is known
//! is told: a part without a percentage is under way, no more.

use std::sync::Arc;

use serde::Serialize;

/// Something to say about work under way, for the `work-progress` event.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Told {
    /// It is at this part, which has a name the window knows (`receive`, `files`).
    Part {
        /// The part.
        part: &'static str,
        /// How much of the part is done, 0 to 100, when that is known.
        percent: Option<u8>,
    },
    /// The steps to come, in order; the first one starts now.
    Steps {
        /// Every step.
        steps: Vec<Step>,
    },
    /// So many steps are done, and the next one starts.
    Step {
        /// How many are done.
        done: usize,
        /// Of how many.
        of: usize,
    },
}

/// One step of work in several.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// What it makes: a commit's summary, a branch.
    pub name: String,
    /// How much there is to do, compared with the other steps.
    pub size: usize,
}

/// Who is told.
pub type Listener = Arc<dyn Fn(Told) + Send + Sync>;

/// A progress line of git, such as `remote: Counting objects:  45% (450/1000)`.
#[derive(Debug, PartialEq)]
pub struct Line<'a> {
    /// The other side does this.
    pub remote: bool,
    /// What git calls it.
    pub phase: &'a str,
    /// 0 to 100.
    pub percent: u8,
}

/// Reads a progress line; `None` for any other.
pub fn progress_line(line: &str) -> Option<Line<'_>> {
    let (remote, line) = line.strip_prefix("remote:").map_or((false, line), |l| (true, l));
    let (phase, rest) = line.split_once(':')?;
    let percent: u8 = rest.split_once('%')?.0.trim().parse().ok()?;
    Some(Line { remote, phase: phase.trim(), percent: percent.min(100) })
}

/// The numbers of a rebase's `Rebasing (3/10)`, whatever the language: which commit, of how many.
fn rebase_line(line: &str) -> Option<(usize, usize)> {
    let (_, numbers) = line.strip_suffix(')')?.rsplit_once(" (")?;
    let (at, of) = numbers.split_once('/')?;
    Some((at.parse().ok()?, of.parse().ok()?))
}

/// What a line git printed on stderr says about the progress of `command`; `None` when it is not
/// about that and belongs in an error message.
pub fn read(command: &str, line: &str) -> Option<Told> {
    if command == "rebase" {
        // Printed as the commit starts.
        let (at, of) = rebase_line(line)?;
        return Some(Told::Step { done: at.saturating_sub(1), of });
    }
    let l = progress_line(line)?;
    let (part, percent) = match (command, l.remote, l.phase) {
        ("push", true, _) => ("remote", l.percent),
        // Counting, then compressing: each is half of getting ready.
        ("push", _, "Counting objects") => ("prepare", l.percent / 2),
        ("push", _, "Compressing objects") => ("prepare", 50 + l.percent / 2),
        ("push", _, "Writing objects") => ("send", l.percent),
        (_, true, "Counting objects") => ("connect", l.percent / 2),
        (_, true, "Compressing objects") => ("connect", 50 + l.percent / 2),
        (_, _, "Receiving objects" | "Unpacking objects") => ("receive", l.percent),
        (_, _, "Resolving deltas") => ("resolve", l.percent),
        // Progress all the same, so no part of an error.
        _ => return Some(Told::Part { part: "", percent: None }),
    };
    Some(Told::Part { part, percent: Some(percent) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(part: &'static str, percent: u8) -> Option<Told> {
        Some(Told::Part { part, percent: Some(percent) })
    }

    #[test]
    fn a_fetch_tells_what_it_receives() {
        assert_eq!(read("fetch", "remote: Counting objects:  50% (5/10)"), part("connect", 25));
        assert_eq!(read("fetch", "Receiving objects:  45% (450/1000), 1.2 MiB | 2 MiB/s"), part("receive", 45));
        assert_eq!(read("fetch", "Resolving deltas: 100% (3/3), done."), part("resolve", 100));
    }

    #[test]
    fn a_push_tells_the_two_sides_apart() {
        assert_eq!(read("push", "Counting objects: 100% (5/5), done."), part("prepare", 50));
        assert_eq!(read("push", "Writing objects:  10% (1/10)"), part("send", 10));
        assert_eq!(read("push", "remote: Resolving deltas:  20% (1/5)"), part("remote", 20));
    }

    #[test]
    fn a_rebase_counts_its_commits_in_any_language() {
        assert_eq!(read("rebase", "Rebasing (3/10)"), Some(Told::Step { done: 2, of: 10 }));
        assert_eq!(read("rebase", "Rebase (1/3)"), Some(Told::Step { done: 0, of: 3 }));
    }

    #[test]
    fn errors_are_not_progress() {
        for line in [
            "fatal: could not read from remote repository",
            "error: could not apply 1234567 (one)",
            " ! [rejected] main -> main (fetch first)",
            "remote: Coverage is below 80%",
            "To https://example.com/x.git",
        ] {
            assert_eq!(read("push", line), None, "{line}");
            assert_eq!(read("rebase", line), None, "{line}");
        }
    }

    #[test]
    fn a_real_push_fetch_and_rebase_are_told() {
        use crate::commands::testing::TestRepo;
        use crate::core::repo_ctx::RepoCtx;
        use std::sync::Mutex;

        let r = TestRepo::new("telling");
        let remote = r.root.join("remote.git");
        r.git(&["init", "-q", "--bare", &remote.to_string_lossy()]);
        r.git(&["remote", "add", "origin", &remote.to_string_lossy()]);
        let heard: Arc<Mutex<Vec<Told>>> = Arc::default();
        let to = heard.clone();
        let ctx = RepoCtx::open(&r.dir).telling(Arc::new(move |t| to.lock().unwrap().push(t)));
        let told = || std::mem::take(&mut *heard.lock().unwrap());

        ctx.run_env(&["push", "origin", "main"], &[]).unwrap();
        assert!(told().contains(&part("send", 100).unwrap()));

        // Refused: the error says why, without the progress lines.
        r.git(&["commit", "-q", "--amend", "-m", "other"]);
        let e = ctx.run_env(&["push", "origin", "main"], &[]).unwrap_err();
        assert!(e.contains("rejected") && !e.contains('%'), "{e}");

        r.git(&["checkout", "-q", "-b", "side"]);
        for n in ["b", "c"] {
            r.commit(&format!("{n}.txt"), n, n);
        }
        r.git(&["checkout", "-q", "main"]);
        r.commit("d.txt", "d", "d");
        r.git(&["checkout", "-q", "side"]);
        told();
        let _lane = ctx.write_lane();
        ctx.run_env(&["rebase", "main"], &[]).unwrap();
        assert_eq!(told(), [0, 1].map(|done| Told::Step { done, of: 2 }));
    }
}
