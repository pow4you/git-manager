//! Timed work: pushes and commits queued for a set time, and drip-feed pushes (one commit of a
//! branch at a time). The queue lives in `app.db` and is shared by the open app (a background
//! thread) and the headless `--run-queue` mode that Windows Task Scheduler starts while the app
//! is closed. Each change is one transaction, which the other process waits for; none is open
//! while git runs.
//!
//! Every item records what it expects to find: a push the branch tip at scheduling time, a
//! plan the commits its branches are at. If that changed, the item fails with the reason and
//! stays in the queue. Nothing is ever forced.
//!
//! A [`Queue`] is the queue in one database. What reads a repository takes its `&RepoCtx`;
//! a queued item runs in a context for the repository it names.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::core::git;
use crate::core::repo_ctx::{Contexts, RepoCtx};
use crate::core::repo_state::{current_branch, ensure_idle, now};
use crate::core::store::{Db, Problem};
use crate::services::changes::engine::{self, Drafted, LaneChoice, PlannedCommit};
use crate::services::runs::checks;

/// The app identifier from tauri.conf.json; the headless mode derives the config dir from it.
pub const IDENTIFIER: &str = "dev.lea.gitmanager";
/// Name of the Windows scheduled task.
pub const TASK: &str = "Git Manager queue";
/// How often the scheduled task runs the queue, in minutes.
pub const TASK_MINUTES: u32 = 5;
/// Finished items stay visible this long.
const KEEP_DONE_SECS: i64 = 7 * 24 * 3600;
/// A running item older than this was interrupted (the app or the machine stopped).
const STALE_RUNNING_SECS: i64 = 15 * 60;

/// What a queued item does.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Action {
    /// Push `commit` (or the whole branch when `None`) to `remote`, as `refs/heads/<branch>`.
    #[serde(rename_all = "camelCase")]
    Push {
        /// The local branch.
        branch: String,
        /// The remote to push to.
        remote: String,
        /// Local branch tip when it was scheduled.
        expect: String,
        /// The commit to push (a drip-feed step); None pushes the whole branch.
        commit: Option<String>,
        /// Push it also when a check found that one of its commits fails.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        allow_failing: bool,
    },
    /// Place the commits of a reviewed plan on their branches.
    #[serde(rename_all = "camelCase")]
    Plan {
        /// The commits, written when they were queued.
        drafted: Drafted,
    },
    /// Commit `tree` on `branch`, on top of `parent`. Only in queues from before plans were
    /// queued.
    #[serde(rename_all = "camelCase")]
    Commit {
        /// The branch to commit on.
        branch: String,
        /// The commit message.
        message: String,
        /// The tree to commit (what was staged when it was queued).
        tree: String,
        /// The commit it goes on top of; None for a first commit.
        parent: Option<String>,
    },
}

/// Where a queued item is.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Waiting for its due time.
    Pending,
    /// Running now.
    Running,
    /// Ran successfully.
    Done,
    /// Ran and failed; see its message.
    Failed,
}

/// A queued push or commit.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Unique id.
    pub id: String,
    /// The repository, with forward slashes.
    pub repo: String,
    /// What it does, shown in the queue.
    pub label: String,
    /// The action.
    pub action: Action,
    /// Unix seconds.
    pub due: i64,
    /// When it was queued, unix seconds.
    pub created: i64,
    /// Where it is.
    pub state: State,
    /// Result, or why it failed.
    pub message: Option<String>,
    /// When it started running, unix seconds.
    pub started: Option<i64>,
    /// When it finished, unix seconds.
    pub finished: Option<i64>,
    /// Drip-feed series: steps run in order, and a failed step holds the later ones.
    pub group: Option<String>,
    /// This item's step in its drip-feed, from 1.
    pub step: Option<u32>,
    /// How many steps its drip-feed has.
    pub steps: Option<u32>,
}

/// What `queue.json` held, before the store.
#[derive(Deserialize)]
struct QueueFile {
    /// Every item.
    items: Vec<Item>,
}

/// The result of running one item, for notifications and the `queue-ran` event.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The item's id.
    pub id: String,
    /// Its repository.
    pub repo: String,
    /// Its label.
    pub label: String,
    /// Whether it succeeded.
    pub ok: bool,
    /// What happened, or why it failed.
    pub message: String,
}

/// Now, in unix seconds.
pub fn now_secs() -> i64 {
    now()
}

impl State {
    /// Its name in the database, the same as in the frontend.
    fn name(self) -> &'static str {
        match self {
            State::Pending => "pending",
            State::Running => "running",
            State::Done => "done",
            State::Failed => "failed",
        }
    }

    fn named(name: &str) -> Result<Self, Problem> {
        [State::Pending, State::Running, State::Done, State::Failed]
            .into_iter()
            .find(|s| s.name() == name)
            .ok_or_else(|| format!("The queue has an item in an unknown state ({name}).").into())
    }
}

/// Every queued item, in the order they were added.
fn load(c: &Connection) -> Result<Vec<Item>, Problem> {
    let mut q = c.prepare(
        "SELECT id, repo, label, action, due, created, state, message, started, finished,
                series, step, steps
         FROM queue_item ORDER BY position",
    )?;
    let mut rows = q.query([])?;
    let mut items = Vec::new();
    while let Some(r) = rows.next()? {
        items.push(Item {
            id: r.get(0)?,
            repo: r.get(1)?,
            label: r.get(2)?,
            action: serde_json::from_str(&r.get::<_, String>(3)?)?,
            due: r.get(4)?,
            created: r.get(5)?,
            state: State::named(&r.get::<_, String>(6)?)?,
            message: r.get(7)?,
            started: r.get(8)?,
            finished: r.get(9)?,
            group: r.get(10)?,
            step: r.get(11)?,
            steps: r.get(12)?,
        });
    }
    Ok(items)
}

/// Make `items` the queue.
fn write(tx: &Transaction, items: &[Item]) -> Result<(), Problem> {
    tx.execute("DELETE FROM queue_item", [])?;
    let mut q = tx.prepare(
        "INSERT INTO queue_item (id, repo, label, action, due, created, state, message, started,
                                 finished, series, step, steps)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for i in items {
        q.execute(params![
            i.id,
            i.repo,
            i.label,
            serde_json::to_string(&i.action)?,
            i.due,
            i.created,
            i.state.name(),
            i.message,
            i.started,
            i.finished,
            i.group,
            i.step,
            i.steps,
        ])?;
    }
    Ok(())
}

/// A new item id, unique within the session (through `made`) and across processes.
fn new_id(made: &AtomicU32) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!(
        "{:x}-{:x}-{:x}",
        now(),
        nanos,
        made.fetch_add(1, Ordering::SeqCst)
    )
}

/// The ref that keeps queued commits reachable until they are on a branch.
fn keep_ref(id: &str) -> String {
    format!("refs/git-manager/queue/{id}")
}

/// The queue and whether the scheduled task that runs it is set up.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QueueState {
    /// Every queued item, finished ones included.
    pub items: Vec<Item>,
    /// The Windows scheduled task that runs the queue while the app is closed.
    pub scheduler: Scheduler,
}

/// The queue, in `app.db`, shared by the open app and the headless mode.
#[derive(Clone)]
pub struct Queue {
    db: Db,
    /// Where items get the context of the repository they name.
    contexts: Contexts,
    /// How many ids this session made.
    made: Arc<AtomicU32>,
    /// Whether a Windows scheduled task runs the queue while the app is closed (not in tests).
    scheduler: bool,
}

impl Queue {
    /// The queue in `db`, running items in `contexts`.
    pub fn new(db: Db, contexts: Contexts) -> Self {
        Self {
            db,
            contexts,
            made: Arc::default(),
            scheduler: true,
        }
    }

    /// The same queue, but never touching the Windows scheduled task (for tests).
    #[cfg(test)]
    pub fn without_scheduler(self) -> Self {
        Self {
            scheduler: false,
            ..self
        }
    }

    /// The database, with the queue from before the store in it. A file that is not valid
    /// counts as an empty queue.
    fn db(&self) -> &Db {
        let import = self
            .db
            .import("queue.json", |tx, old: QueueFile| write(tx, &old.items));
        if let Err(e) = import {
            log::warn!("the queue from before was not taken over: {e}");
        }
        &self.db
    }

    /// Change the queue with `f`. No other change, here or in another process, happens between
    /// what `f` sees and what it leaves.
    fn update<T>(&self, f: impl FnOnce(&mut Vec<Item>) -> Result<T, String>) -> Result<T, String> {
        self.db().change(|tx| {
            let before = load(tx)?;
            let mut items = before.clone();
            let out = f(&mut items)?;
            if items != before {
                write(tx, &items)?;
            }
            Ok(out)
        })
    }

    /// The queue and its scheduled task, kept in step: what the frontend shows after every
    /// change.
    pub fn state(&self) -> Result<QueueState, String> {
        let scheduler = self.sync_scheduler();
        Ok(QueueState {
            items: self.list()?,
            scheduler,
        })
    }

    /// Make an item due now and run what is due right away.
    pub fn run_now(&self, id: &str) -> Result<Vec<Outcome>, String> {
        self.make_due(id)?;
        let outcomes = self.run_due(now());
        self.sync_scheduler();
        Ok(outcomes)
    }

    /// While the app is open: run what is due every `every`, show failures as notifications and
    /// hand what ran to `ran`. Never returns.
    pub fn keep_running(&self, every: Duration, ran: impl Fn(&[Outcome])) -> ! {
        self.sync_scheduler();
        loop {
            let outcomes = self.run_due(now());
            if !outcomes.is_empty() {
                notify_outcomes(&outcomes, true);
                self.sync_scheduler();
                ran(&outcomes);
            }
            std::thread::sleep(every);
        }
    }

    /// All items: pending and running first by due time, then finished ones, newest first.
    /// Finished items older than a week are dropped.
    pub fn list(&self) -> Result<Vec<Item>, String> {
        self.update(|items| {
            let cutoff = now() - KEEP_DONE_SECS;
            items.retain(|i| i.state != State::Done || i.finished.unwrap_or(i.due) >= cutoff);
            let mut out = items.clone();
            out.sort_by_key(|i| match i.state {
                State::Pending | State::Running => (0, i.due),
                State::Failed => (1, -i.finished.unwrap_or(0)),
                State::Done => (2, -i.finished.unwrap_or(0)),
            });
            Ok(out)
        })
    }

    /// Whether anything is pending or running, without waiting for a change.
    pub fn has_pending(&self) -> bool {
        self.db().read(load).is_ok_and(|items| {
            items
                .iter()
                .any(|i| matches!(i.state, State::Pending | State::Running))
        })
    }
}

/// The remote a branch pushes to: its configured remote, else the chosen main remote or `origin`,
/// else the only remote.
pub fn remote_for(ctx: &RepoCtx, branch: &str) -> Result<String, String> {
    if let Some(r) = ctx.try_run(&["config", "--get", &format!("branch.{branch}.remote")],
    )
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty() && s != ".")
    {
        return Ok(r);
    }
    let remotes: Vec<String> = ctx.run(&["remote"])?
        .lines()
        .map(str::to_string)
        .collect();
    // The main remote, unless it is only the first by name of several.
    let main = crate::services::remotes::chosen(ctx).unwrap_or_else(|| "origin".into());
    if remotes.contains(&main) {
        return Ok(main);
    }
    match remotes.as_slice() {
        [only] => Ok(only.clone()),
        [] => Err("This repository has no remote to push to.".into()),
        _ => Err(format!(
            "Set an upstream for {branch} first; there are several remotes."
        )),
    }
}

impl Queue {
    /// A pending item due at `due`, made now.
    fn base_item(&self, repo: &Path, label: String, action: Action, due: i64) -> Item {
        Item {
            id: new_id(&self.made),
            repo: repo.to_string_lossy().replace('\\', "/"),
            label,
            action,
            due,
            created: now(),
            state: State::Pending,
            message: None,
            started: None,
            finished: None,
            group: None,
            step: None,
            steps: None,
        }
    }

    /// Queue a push of a whole branch.
    pub fn add_push(&self, ctx: &RepoCtx, branch: &str, due: i64) -> Result<Item, String> {
        let remote = remote_for(ctx, branch)?;
        let tip = ctx.branch_tip(branch)?;
        if ctx.rev(&format!("refs/remotes/{remote}/{branch}")).as_deref() == Some(tip.as_str()) {
            return Err(format!(
                "{remote}/{branch} already has every commit of {branch}."
            ));
        }
        let item = self.base_item(
            ctx.path(),
            format!("Push {branch} to {remote}"),
            Action::Push {
                branch: branch.into(),
                remote,
                expect: tip,
                commit: None,
                allow_failing: true,
            },
            due,
        );
        self.update(|items| {
            items.push(item.clone());
            Ok(item)
        })
    }
}

/// A commit a drip-feed would push.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DripCommit {
    /// The full hash.
    pub hash: String,
    /// The subject line.
    pub subject: String,
    /// Author date, unix seconds.
    pub time: i64,
}

/// What a drip-feed of a branch would push.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DripSource {
    /// The local branch.
    pub branch: String,
    /// The remote it pushes to.
    pub remote: String,
    /// Commits the remote does not have, oldest first (first parents only).
    pub commits: Vec<DripCommit>,
    /// The commits that would go out and failed their last check, oldest first; also ones that a
    /// merge brings along.
    pub failing: Vec<DripCommit>,
}

/// Those of the commits `args` lists that failed their last check, oldest first.
fn failing(ctx: &RepoCtx, args: &[&str]) -> Result<Vec<DripCommit>, String> {
    let listed = drip_commits(ctx, args)?;
    let failed = checks::failing(ctx, listed.iter().map(|c| c.hash.as_str()));
    Ok(listed.into_iter().filter(|c| failed.contains(&c.hash)).collect())
}

/// The commits `args` lists, oldest first.
fn drip_commits(ctx: &RepoCtx, args: &[&str]) -> Result<Vec<DripCommit>, String> {
    let out = ctx.run(&[&["log", "--reverse", "--format=%H%x00%ct%x00%s"], args].concat())?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\0');
            Some(DripCommit {
                hash: p.next()?.to_string(),
                time: p.next()?.parse().ok()?,
                subject: p.next().unwrap_or("").to_string(),
            })
        })
        .collect())
}

/// Why commits that fail are not pushed; empty when there are none.
fn refuse_failing(failing: &[DripCommit]) -> Result<(), String> {
    match failing.first() {
        None => Ok(()),
        Some(c) => Err(format!(
            "{} \"{}\" failed its check. Fix it, check it again, or allow failing commits.",
            git::short_sha(&c.hash),
            c.subject
        )),
    }
}

/// The commits a drip-feed would push one by one.
pub fn drip_source(ctx: &RepoCtx, branch: &str) -> Result<DripSource, String> {
    let remote = remote_for(ctx, branch)?;
    ctx.branch_tip(branch)?;
    let local = format!("refs/heads/{branch}");
    let tracking = format!("refs/remotes/{remote}/{branch}");
    let mut args = vec![local.as_str()];
    let not_tracking = format!("^{tracking}");
    if ctx.rev(&tracking).is_some() {
        args.push(&not_tracking);
    } else {
        args.extend(["--not", "--remotes"]);
    }
    Ok(DripSource {
        branch: branch.into(),
        remote,
        failing: failing(ctx, &args)?,
        commits: drip_commits(ctx, &[&["--first-parent"], &args[..]].concat())?,
    })
}

impl Queue {
    /// Queue one push per unpushed commit of `branch`, at the given times (one per commit, in
    /// order). Refuses when one of them failed its check, unless `allow_failing`; the steps ask
    /// again when they run.
    pub fn add_drip(
        &self,
        ctx: &RepoCtx,
        branch: &str,
        dues: &[i64],
        allow_failing: bool,
    ) -> Result<Vec<Item>, String> {
        let src = drip_source(ctx, branch)?;
        if src.commits.is_empty() {
            return Err(format!(
                "{} already has every commit of {branch}.",
                src.remote
            ));
        }
        if dues.len() != src.commits.len() {
            return Err(
                "The branch changed while the drip-feed was being planned; open it again.".into(),
            );
        }
        if dues.windows(2).any(|w| w[1] < w[0]) {
            return Err("The push times must be in order.".into());
        }
        if !allow_failing {
            refuse_failing(&src.failing)?;
        }
        let tip = ctx.branch_tip(branch)?;
        let group = new_id(&self.made);
        let n = src.commits.len() as u32;
        let items: Vec<Item> = src
            .commits
            .iter()
            .zip(dues)
            .enumerate()
            .map(|(i, (c, &due))| {
                let mut item = self.base_item(
                    ctx.path(),
                    format!(
                        "Push {} of {n} of {branch} to {}: {} {}",
                        i + 1,
                        src.remote,
                        git::short_sha(&c.hash),
                        c.subject
                    ),
                    Action::Push {
                        branch: branch.into(),
                        remote: src.remote.clone(),
                        expect: tip.clone(),
                        commit: Some(c.hash.clone()),
                        allow_failing,
                    },
                    due,
                );
                item.group = Some(group.clone());
                item.step = Some(i as u32 + 1);
                item.steps = Some(n);
                item
            })
            .collect();
        self.update(|all| {
            all.extend(items.iter().cloned());
            Ok(items)
        })
    }

    /// Queue a reviewed plan: its commits are written now and go on their branches at `due`.
    pub fn add_plan(
        &self,
        ctx: &RepoCtx,
        commits: &[PlannedCommit],
        lanes: &[LaneChoice],
        merge_back: bool,
        due: i64,
    ) -> Result<Item, String> {
        let _lane = ctx.write_lane();
        ensure_idle(ctx)?;
        current_branch(ctx).map_err(|_| "Check out a branch first.".to_string())?;
        let drafted = engine::draft(ctx, commits, lanes, merge_back, due)?;
        let more = match drafted.commits.len() {
            1 => String::new(),
            n => format!(" and {} more", n - 1),
        };
        let label = format!(
            "Commit on {}: {}{more}",
            drafted.branches().join(", "),
            ctx.subject(&drafted.commits[0].hash)
        );
        // Keeps the commits until they are on a branch (git gc prunes unreachable objects).
        let all = drafted.all().to_string();
        let item = self.base_item(ctx.path(), label, Action::Plan { drafted }, due);
        ctx.run(&["update-ref", &keep_ref(&item.id), &all])?;
        self.update(|items| {
            items.push(item.clone());
            Ok(item)
        })
    }
}

/// Drop the keep ref of a commit item once it ran.
fn drop_keep_ref(ctx: &RepoCtx, item: &Item) {
    let _lane = ctx.write_lane();
    if matches!(item.action, Action::Plan { .. } | Action::Commit { .. }) {
        let _ = ctx.run(&["update-ref", "-d", &keep_ref(&item.id)]);
    }
}

impl Queue {
    /// Remove an item; with `rest_of_group`, also the later steps of its drip-feed.
    pub fn cancel(&self, id: &str, rest_of_group: bool) -> Result<(), String> {
        let removed = self.update(|items| {
            let item = items
                .iter()
                .find(|i| i.id == id)
                .cloned()
                .ok_or("That item is no longer queued.")?;
            if item.state == State::Running {
                return Err("It is running right now.".into());
            }
            let gone = |i: &Item| {
                i.id == id
                    || (rest_of_group
                        && i.group.is_some()
                        && i.group == item.group
                        && i.step >= item.step
                        && i.state != State::Running
                        && i.state != State::Done)
            };
            let removed: Vec<Item> = items.iter().filter(|i| gone(i)).cloned().collect();
            items.retain(|i| !gone(i));
            Ok(removed)
        })?;
        for item in &removed {
            drop_keep_ref(&self.contexts.get(&item.repo), item);
        }
        Ok(())
    }

    /// Make an item due now (also to retry a failed one).
    pub fn make_due(&self, id: &str) -> Result<(), String> {
        self.update(|items| {
            let item = items
                .iter_mut()
                .find(|i| i.id == id)
                .ok_or("That item is no longer queued.")?;
            match item.state {
                State::Running => return Err("It is running already.".into()),
                State::Done => return Err("It has run already.".into()),
                _ => {}
            }
            item.state = State::Pending;
            item.due = item.due.min(now());
            item.message = None;
            Ok(())
        })
    }

    /// Remove the items that ran successfully.
    pub fn clear_finished(&self) -> Result<(), String> {
        self.update(|items| {
            items.retain(|i| i.state != State::Done);
            Ok(())
        })
    }
}

/// Whether an earlier step of the item's drip-feed has not run yet.
fn held(items: &[Item], item: &Item) -> bool {
    item.group.is_some()
        && items
            .iter()
            .any(|o| o.group == item.group && o.step < item.step && o.state != State::Done)
}

impl Queue {
    /// Take the next due item and mark it running.
    fn claim(&self, at: i64) -> Result<Option<Item>, String> {
        self.update(|items| {
            for i in items.iter_mut() {
                if i.state == State::Running && i.started.is_some_and(|s| at - s > STALE_RUNNING_SECS) {
                    i.state = State::Failed;
                    i.message = Some(
                        "Interrupted before it finished; check the branch and run it again.".into(),
                    );
                    i.finished = Some(at);
                }
            }
            let snapshot = items.clone();
            let next = items
                .iter_mut()
                .filter(|i| i.state == State::Pending && i.due <= at && !held(&snapshot, i))
                .min_by_key(|i| (i.due, i.step));
            Ok(next.map(|i| {
                i.state = State::Running;
                i.started = Some(at);
                i.clone()
            }))
        })
    }

    /// Mark an item done or failed with the result's message.
    fn finish(&self, id: &str, result: &Result<String, String>) -> Result<(), String> {
        self.update(|items| {
            if let Some(i) = items.iter_mut().find(|i| i.id == id) {
                i.state = if result.is_ok() {
                    State::Done
                } else {
                    State::Failed
                };
                i.message = Some(match result {
                    Ok(m) | Err(m) => m.trim().to_string(),
                });
                i.finished = Some(now());
            }
            Ok(())
        })
    }

    /// Run every item that is due, one after another.
    pub fn run_due(&self, at: i64) -> Vec<Outcome> {
        let mut out = Vec::new();
        while let Ok(Some(item)) = self.claim(at) {
            log::info!("queue: running {} ({}) in {}", item.id, item.label, item.repo);
            let ctx = self.contexts.get(&item.repo);
            let result = execute(&ctx, &item);
            match &result {
                Ok(m) => log::info!("queue: {} done: {}", item.id, m.trim()),
                Err(e) => log::warn!("queue: {} failed: {}", item.id, crate::core::redact::secrets(e.trim())),
            }
            if self.finish(&item.id, &result).is_err() {
                break;
            }
            if result.is_ok() {
                drop_keep_ref(&ctx, &item);
            }
            out.push(Outcome {
                id: item.id.clone(),
                repo: item.repo.clone(),
                label: item.label.clone(),
                ok: result.is_ok(),
                message: match result {
                    Ok(m) | Err(m) => m.trim().to_string(),
                },
            });
        }
        out
    }
}

/// Run one item's action in its repository; the message describes what happened.
fn execute(ctx: &RepoCtx, item: &Item) -> Result<String, String> {
    if !ctx.path().is_dir() {
        return Err(format!("{} does not exist any more.", item.repo));
    }
    match &item.action {
        Action::Push {
            branch,
            remote,
            expect,
            commit,
            allow_failing,
        } => {
            let tip = ctx.branch_tip(branch)?;
            if &tip != expect {
                return Err(format!(
                    "{branch} has changed since this was scheduled (it was at {}, now {}). Schedule it again.",
                    git::short_sha(expect),
                    git::short_sha(&tip)
                ));
            }
            // A whole-branch push and the last drip step push the branch itself, which also
            // sets the upstream (git cannot set one from a bare commit).
            let whole = commit.is_none() || commit.as_deref() == Some(tip.as_str());
            let local = format!("refs/heads/{branch}");
            let what = if whole {
                local.as_str()
            } else {
                commit.as_deref().unwrap_or(expect)
            };
            if commit.is_some() && !allow_failing {
                let not_there = format!("--remotes={remote}");
                refuse_failing(&failing(ctx, &[what, "--not", &not_there])?)?;
            }
            let spec = format!("{what}:refs/heads/{branch}");
            let mut args = vec!["push"];
            if whole {
                args.push("--set-upstream");
            }
            args.extend([remote.as_str(), spec.as_str()]);
            ctx.run_env(&args, &[])?;
            Ok(match commit {
                Some(c) => format!("Pushed {} to {remote}/{branch}.", git::short_sha(c)),
                None => format!("Pushed {branch} to {remote}."),
            })
        }
        Action::Commit {
            branch,
            message,
            tree,
            parent,
        } => {
            let _lane = ctx.write_lane();
            let drafted = Drafted::from_tree(ctx, branch, parent.as_deref(), tree, message)?;
            engine::apply_drafted(ctx, &drafted)
        }
        Action::Plan { drafted } => {
            let _lane = ctx.write_lane();
            engine::apply_drafted(ctx, drafted)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// While the app is closed

/// Whether a scheduled task runs the queue while the app is closed.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scheduler {
    /// A scheduled task can run the queue on this system.
    pub supported: bool,
    /// The task exists (there is something queued).
    pub active: bool,
    /// Why creating or removing the scheduled task failed, if it did.
    pub error: Option<String>,
}

/// Scheduled tasks are only used on Windows, and `GIT_MANAGER_NO_SCHEDULER` turns them off
/// (tests).
fn scheduler_disabled() -> bool {
    !cfg!(windows) || std::env::var_os("GIT_MANAGER_NO_SCHEDULER").is_some()
}

#[cfg(windows)]
fn schtasks(args: &[&str], raw: Option<&str>) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new("schtasks");
    cmd.args(args).creation_flags(CREATE_NO_WINDOW);
    if let Some(r) = raw {
        cmd.raw_arg(r);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Could not run schtasks: {e}"))?;
    log::info!("schtasks {} exit {:?}", args.join(" "), out.status.code());
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Without Windows there is no scheduler.
#[cfg(not(windows))]
fn schtasks(_args: &[&str], _raw: Option<&str>) -> Result<String, String> {
    Err("Scheduled tasks are only set up on Windows for now.".into())
}

impl Queue {
    /// Create the scheduled task while something is queued, and remove it when nothing is.
    pub fn sync_scheduler(&self) -> Scheduler {
        if !self.scheduler || scheduler_disabled() {
            return Scheduler {
                supported: false,
                active: false,
                error: None,
            };
        }
        let pending = self.has_pending();
        let exists = schtasks(&["/Query", "/TN", TASK], None).is_ok();
        let result = if pending {
            std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| {
                    let tr = format!("/TR \"\\\"{}\\\" --run-queue\"", exe.display());
                    let minutes = TASK_MINUTES.to_string();
                    schtasks(
                        &[
                            "/Create", "/F", "/SC", "MINUTE", "/MO", &minutes, "/TN", TASK,
                        ],
                        Some(&tr),
                    )
                    .map(|_| ())
                })
        } else if exists {
            schtasks(&["/Delete", "/F", "/TN", TASK], None).map(|_| ())
        } else {
            Ok(())
        };
        Scheduler {
            supported: true,
            active: pending && result.is_ok(),
            error: result.err(),
        }
    }
}

/// The app's config dir without Tauri, the same path Tauri's `app_config_dir` gives.
pub fn config_dir_without_app() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(base.join(IDENTIFIER))
}

/// The folder for copies that can be loaded again (Tauri's `app_cache_dir`), found the same way.
pub fn cache_dir_without_app() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Caches"))
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".cache")))
    }?;
    Some(base.join(IDENTIFIER))
}

/// A desktop notification. Release builds on Windows show it under the installed app's name.
pub fn notify(title: &str, body: &str) {
    let mut n = notify_rust::Notification::new();
    n.summary(title).body(body).appname("Git Manager");
    #[cfg(all(windows, not(debug_assertions)))]
    n.app_id(IDENTIFIER);
    let _ = n.show();
}

/// Show a notification per outcome (failures only when asked).
pub fn notify_outcomes(outcomes: &[Outcome], failures_only: bool) {
    for o in outcomes.iter().filter(|o| !failures_only || !o.ok) {
        let repo = o.repo.rsplit('/').next().unwrap_or(&o.repo);
        if o.ok {
            notify(&format!("{repo}: {}", o.label), &o.message);
        } else {
            notify(
                &format!("{repo}: could not run \"{}\"", o.label),
                &format!("{} It stays in the queue.", o.message),
            );
        }
    }
}

/// `git-manager --run-queue`: run what is due, notify, and keep the scheduled task in step.
pub fn headless(queue: &Queue) {
    let outcomes = queue.run_due(now());
    notify_outcomes(&outcomes, false);
    queue.sync_scheduler();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_matches_the_tauri_config() {
        assert!(
            include_str!("../../../tauri.conf.json")
                .contains(&format!("\"identifier\": \"{IDENTIFIER}\""))
        );
    }

    #[test]
    fn later_drip_steps_wait_for_earlier_ones() {
        let mk = |step: u32, state: State| Item {
            id: step.to_string(),
            repo: String::new(),
            label: String::new(),
            action: Action::Push {
                branch: "b".into(),
                remote: "o".into(),
                expect: "x".into(),
                commit: None,
                allow_failing: false,
            },
            due: 0,
            created: 0,
            state,
            message: None,
            started: None,
            finished: None,
            group: Some("g".into()),
            step: Some(step),
            steps: Some(3),
        };
        let items = vec![
            mk(1, State::Done),
            mk(2, State::Failed),
            mk(3, State::Pending),
        ];
        assert!(!held(&items, &items[1]));
        assert!(held(&items, &items[2]));
    }
}
