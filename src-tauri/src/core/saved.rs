//! Saved answers (backend rework, step 6): what git last said about a repository, in `cache.db`,
//! so that it opens before git has answered.
//!
//! A service describes a read once, as a [`Read`]: its domain, what the answer depends on and how
//! to ask git. The window asks for it with [`Read::answer`] and says what it accepts:
//!
//! - nothing saved (`since` is `None`): the true answer, as after every action. When no ref moved
//!   since the saved one, the read may use it and start less git, or none.
//! - any saved answer (`since` is 0), when a repository opens: it comes at once, marked stale, and
//!   git is asked in the background. When that is done, [`StateChanged`] tells the window which
//!   version is the true one; if it is the one shown, there is nothing to do.
//! - a saved answer of version `since` or newer: the one that [`StateChanged`] told about.
//!
//! Nothing here is the user's data. An answer that cannot be saved or read is asked for again.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::OptionalExtension;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::core::redact;
use crate::core::repo_ctx::RepoCtx;
use crate::core::repo_state::now;
use crate::core::store::repo_key;

/// A longer answer is not saved: reading it back would no longer be quick.
const LONGEST: usize = 8 << 20;
/// How long the answers of a repository that is not opened are kept, in seconds.
const KEPT_FOR: i64 = 90 * 86_400;
/// After how long an answer that did not change is marked as still in use, in seconds.
const MARK_AFTER: i64 = 86_400;

/// Something the window asks about a repository, and how to find out.
pub struct Read<T> {
    /// Its name, as [`StateChanged`] gives it.
    pub domain: &'static str,
    /// A number that changes when what the answer depends on does, found without git (see
    /// [`refs::fingerprint`](crate::core::refs::fingerprint)); `None` when only git can tell.
    pub basis: fn(&RepoCtx) -> Option<u64>,
    /// Ask git. It gets the saved answer when that has the basis of now.
    pub ask: fn(&RepoCtx, Option<T>) -> Result<T, String>,
}

impl<T> Clone for Read<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Read<T> {}

/// An answer to a [`Read`].
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Answer<T> {
    /// Goes up when the answer changes; 0 when it could not be saved.
    pub version: u64,
    /// An earlier answer: git is being asked, and [`StateChanged`] follows.
    pub stale: bool,
    pub value: T,
}

impl<T> Answer<T> {
    /// The same with `value` in place of what it holds.
    pub fn with<U>(self, value: U) -> Answer<U> {
        Answer {
            version: self.version,
            stale: self.stale,
            value,
        }
    }
}

/// Git was asked after a stale answer was given. The app sends it as the `state-changed` event.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StateChanged {
    pub repo: String,
    pub domain: &'static str,
    /// The version of the true answer, the same as before when nothing had changed. 0 when git
    /// could not say or the answer was not saved: asking for it tells.
    pub version: u64,
}

type Tell = Arc<dyn Fn(StateChanged) + Send + Sync>;

/// What the reads share while the app runs.
#[derive(Default)]
struct Shared {
    /// Numbers the reads in the order they started.
    started: AtomicU64,
    /// By repository and domain, the number of the read that was saved last. A read that started
    /// before it saw an older repository and must not replace it.
    newest: Mutex<HashMap<(String, &'static str), u64>>,
    /// Tells the window.
    tell: Mutex<Option<Tell>>,
}

/// Call `tell` with every [`StateChanged`] from here on.
pub fn on_change(ctx: &RepoCtx, tell: impl Fn(StateChanged) + Send + Sync + 'static) {
    *lock(&ctx.shared::<Shared>().tell) = Some(Arc::new(tell));
}

/// A basis for answers that only git can check.
pub fn no_basis(_: &RepoCtx) -> Option<u64> {
    None
}

/// A saved answer as it is in the database.
struct Row {
    version: u64,
    basis: Option<u64>,
    text: String,
    at: i64,
}

impl<T: Serialize + DeserializeOwned + Send + 'static> Read<T> {
    /// The answer for the window; `since` says which saved one will do (see the module).
    pub fn answer(self, ctx: &RepoCtx, since: Option<u64>) -> Result<Answer<T>, String> {
        let Some(saved) = self.saved(ctx, since) else {
            return self.now(ctx);
        };
        if saved.stale {
            self.look_again(ctx);
        }
        Ok(saved)
    }

    /// The saved answer that `since` accepts. After a stale one, [`Read::look_again`] must follow.
    pub fn saved(self, ctx: &RepoCtx, since: Option<u64>) -> Option<Answer<T>> {
        let least = since?;
        let saved = self.load(ctx).filter(|a| a.version >= least)?;
        Some(Answer {
            stale: least == 0,
            ..saved
        })
    }

    /// The true answer, saved for the next time.
    pub fn now(self, ctx: &RepoCtx) -> Result<Answer<T>, String> {
        let started = 1 + ctx
            .shared::<Shared>()
            .started
            .fetch_add(1, Ordering::Relaxed);
        let before = (self.basis)(ctx);
        let same = before
            .and_then(|_| self.row(ctx))
            .filter(|r| r.basis == before)
            .and_then(|r| serde_json::from_str(&r.text).ok());
        let value = (self.ask)(ctx, same)?;
        // A ref that moved meanwhile may or may not be in the answer.
        let basis = before.filter(|_| (self.basis)(ctx) == before);
        self.save(ctx, started, basis, value)
    }

    /// The last saved answer.
    fn load(self, ctx: &RepoCtx) -> Option<Answer<T>> {
        let row = self.row(ctx)?;
        // A version of the app that answered in another form.
        let value = serde_json::from_str(&row.text).ok()?;
        Some(Answer {
            version: row.version,
            stale: false,
            value,
        })
    }

    fn row(self, ctx: &RepoCtx) -> Option<Row> {
        let found = ctx.cache().read(|c| {
            let sql = "SELECT version, basis, answer, at FROM saved_answer
                       WHERE repo = ?1 AND domain = ?2";
            let row = |r: &rusqlite::Row| {
                Ok(Row {
                    version: r.get::<_, i64>(0)? as u64,
                    basis: r.get::<_, Option<i64>>(1)?.map(|b| b as u64),
                    text: r.get(2)?,
                    at: r.get(3)?,
                })
            };
            Ok(c.query_row(sql, (repo_key(ctx.path()), self.domain), row)
                .optional()?)
        });
        found.unwrap_or_else(|e| {
            log::debug!("could not read the saved {}: {e}", self.domain);
            None
        })
    }

    /// Save what the read numbered `started` found. When a later read was saved already, that
    /// one's answer comes back in its place.
    fn save(
        self,
        ctx: &RepoCtx,
        started: u64,
        basis: Option<u64>,
        value: T,
    ) -> Result<Answer<T>, String> {
        let shared = ctx.shared::<Shared>();
        // Held to the end, so that two reads are saved one after the other.
        let mut newest = lock(&shared.newest);
        let last = newest
            .entry((repo_key(ctx.path()), self.domain))
            .or_default();
        if *last > started
            && let Some(newer) = self.load(ctx)
        {
            return Ok(newer);
        }
        *last = started;
        let version = self.write(ctx, basis, &value).unwrap_or_else(|e| {
            log::debug!("could not save the {}: {e}", self.domain);
            0
        });
        Ok(Answer {
            version,
            stale: false,
            value,
        })
    }

    /// Write the answer if it is a new one, and give its version.
    fn write(self, ctx: &RepoCtx, basis: Option<u64>, value: &T) -> Result<u64, String> {
        let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
        let at = now();
        let before = self.row(ctx);
        if let Some(b) = &before
            && b.text == text
            && b.basis == basis
            && at - b.at < MARK_AFTER
        {
            return Ok(b.version);
        }
        let key = repo_key(ctx.path());
        let version = match &before {
            Some(b) if b.text == text => b.version,
            Some(b) => b.version + 1,
            None => 1,
        };
        ctx.cache().change(|tx| {
            if text.len() > LONGEST {
                let sql = "DELETE FROM saved_answer WHERE repo = ?1 AND domain = ?2";
                tx.execute(sql, (&key, self.domain))?;
                return Ok(0);
            }
            if before.is_none() {
                for table in ["saved_answer", "graph_walk"] {
                    let sql = format!("DELETE FROM {table} WHERE at < ?1");
                    tx.execute(&sql, [at - KEPT_FOR])?;
                }
            }
            tx.execute(
                "INSERT OR REPLACE INTO saved_answer (repo, domain, version, basis, answer, at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (
                    &key,
                    self.domain,
                    version as i64,
                    basis.map(|b| b as i64),
                    &text,
                    at,
                ),
            )?;
            Ok(version)
        })
    }

    /// Ask git in the background and tell the window which version is the true one.
    pub fn look_again(self, ctx: &RepoCtx) {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let version = match catch_unwind(AssertUnwindSafe(|| self.now(&ctx))) {
                Ok(Ok(answer)) => answer.version,
                Ok(Err(e)) => {
                    let e = redact::secrets(&e);
                    log::warn!("could not look at the {} again: {e}", self.domain);
                    0
                }
                // The panic hook logged it.
                Err(_) => 0,
            };
            let tell = lock(&ctx.shared::<Shared>().tell).clone();
            if let Some(tell) = tell {
                tell(StateChanged {
                    repo: ctx.path().to_string_lossy().into_owned(),
                    domain: self.domain,
                    version,
                });
            }
        });
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    type Said = Result<String, String>;

    /// What "git" says in these tests, and how often it was asked.
    struct Git {
        says: Mutex<Said>,
        basis: AtomicU64,
        asked: AtomicU64,
    }

    impl Default for Git {
        fn default() -> Self {
            Self {
                says: Mutex::new(Ok(String::new())),
                basis: AtomicU64::default(),
                asked: AtomicU64::default(),
            }
        }
    }

    const WORD: Read<String> = Read {
        domain: "word",
        basis: |ctx| match ctx.shared::<Git>().basis.load(Ordering::Relaxed) {
            0 => None,
            b => Some(b),
        },
        ask: |ctx, same| {
            let git = ctx.shared::<Git>();
            if let Some(same) = same {
                return Ok(same);
            }
            git.asked.fetch_add(1, Ordering::Relaxed);
            lock(&git.says).clone()
        },
    };

    fn say(ctx: &RepoCtx, what: Result<&str, &str>) {
        *lock(&ctx.shared::<Git>().says) = what.map(Into::into).map_err(Into::into);
    }

    fn asked(ctx: &RepoCtx) -> u64 {
        ctx.shared::<Git>().asked.load(Ordering::Relaxed)
    }

    fn events(ctx: &RepoCtx) -> Receiver<StateChanged> {
        let (send, received) = channel();
        on_change(ctx, move |c| send.send(c).unwrap());
        received
    }

    fn next(events: &Receiver<StateChanged>) -> StateChanged {
        events.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    fn given(a: Answer<String>) -> (u64, bool, String) {
        (a.version, a.stale, a.value)
    }

    #[test]
    fn a_saved_answer_comes_first_and_the_true_one_is_announced() {
        let ctx = RepoCtx::open("/work/card");
        let events = events(&ctx);
        let ask = |since| given(WORD.answer(&ctx, since).unwrap());
        say(&ctx, Ok("one"));
        assert_eq!(ask(Some(0)), (1, false, "one".into()), "nothing saved yet");
        say(&ctx, Ok("two"));
        assert_eq!(ask(Some(0)), (1, true, "one".into()));
        let told = next(&events);
        assert_eq!(
            (told.repo.as_str(), told.domain, told.version),
            ("/work/card", "word", 2)
        );
        let before = asked(&ctx);
        assert_eq!(ask(Some(told.version)), (2, false, "two".into()));
        assert_eq!(asked(&ctx), before, "the answer it was told about is saved");
        // Nothing new: the version stays.
        assert_eq!(ask(Some(0)).0, 2);
        assert_eq!(next(&events).version, 2);
        // Asked for the true answer, and for one that is not there yet.
        say(&ctx, Ok("three"));
        assert_eq!(ask(None), (3, false, "three".into()));
        say(&ctx, Ok("four"));
        assert_eq!(ask(Some(4)), (4, false, "four".into()));
        assert!(
            events.try_recv().is_err(),
            "only a stale answer is followed up"
        );
        // Another repository has its own.
        let other = ctx.at("/work/other");
        assert_eq!(WORD.answer(&other, Some(0)).unwrap().version, 1);
    }

    #[test]
    fn when_git_cannot_say_the_window_is_told_to_ask() {
        let ctx = RepoCtx::open("/work/card");
        let events = events(&ctx);
        say(&ctx, Ok("one"));
        WORD.now(&ctx).unwrap();
        say(&ctx, Err("gone"));
        assert!(WORD.answer(&ctx, Some(0)).unwrap().stale);
        assert_eq!(next(&events).version, 0);
        assert_eq!(WORD.answer(&ctx, None).unwrap_err(), "gone");
    }

    #[test]
    fn git_is_not_asked_while_the_basis_holds() {
        let ctx = RepoCtx::open("/work/card");
        let basis = |b| ctx.shared::<Git>().basis.store(b, Ordering::Relaxed);
        basis(1);
        say(&ctx, Ok("one"));
        WORD.now(&ctx).unwrap();
        say(&ctx, Ok("two"));
        assert_eq!(given(WORD.now(&ctx).unwrap()), (1, false, "one".into()));
        assert_eq!(asked(&ctx), 1);
        basis(2);
        assert_eq!(given(WORD.now(&ctx).unwrap()), (2, false, "two".into()));
        // The same answer under another basis is no new version.
        basis(3);
        assert_eq!(WORD.now(&ctx).unwrap().version, 2);
        assert_eq!(asked(&ctx), 3);
        assert_eq!(WORD.now(&ctx).unwrap().version, 2);
        assert_eq!(asked(&ctx), 3);
    }

    #[test]
    fn an_answer_is_not_trusted_when_the_basis_changed_meanwhile() {
        let read = Read {
            ask: |ctx, same| {
                ctx.shared::<Git>().basis.fetch_add(1, Ordering::Relaxed);
                (WORD.ask)(ctx, same)
            },
            ..WORD
        };
        let ctx = RepoCtx::open("/work/card");
        ctx.shared::<Git>().basis.store(1, Ordering::Relaxed);
        say(&ctx, Ok("one"));
        read.now(&ctx).unwrap();
        assert_eq!(WORD.row(&ctx).unwrap().basis, None);
    }

    #[test]
    fn a_read_that_started_earlier_does_not_replace_a_later_one() {
        let ctx = RepoCtx::open("/work/card");
        assert_eq!(WORD.save(&ctx, 2, None, "new".into()).unwrap().version, 1);
        let late = WORD.save(&ctx, 1, None, "old".into()).unwrap();
        assert_eq!(given(late), (1, false, "new".into()));
        assert_eq!(WORD.load(&ctx).unwrap().value, "new");
    }

    #[test]
    fn what_cannot_be_saved_or_read_is_asked_again() {
        let ctx = RepoCtx::open("/work/card");
        let long = "x".repeat(LONGEST);
        say(&ctx, Ok("short"));
        WORD.now(&ctx).unwrap();
        say(&ctx, Ok(&long));
        assert_eq!(WORD.now(&ctx).unwrap().version, 0);
        assert!(WORD.load(&ctx).is_none(), "the earlier answer is gone too");
        // Another form, from another version of the app.
        let numbers: Read<Vec<u8>> = Read {
            domain: "word",
            basis: no_basis,
            ask: |_, _| Ok(vec![1]),
        };
        say(&ctx, Ok("text"));
        WORD.now(&ctx).unwrap();
        assert_eq!(numbers.answer(&ctx, Some(0)).unwrap().value, [1]);
    }

    #[test]
    fn repositories_that_are_not_opened_are_forgotten() {
        let ctx = RepoCtx::open("/work/old");
        say(&ctx, Ok("one"));
        WORD.now(&ctx).unwrap();
        let age = |days: i64| {
            ctx.cache()
                .change(|tx| {
                    let sql = "UPDATE saved_answer SET at = at - ?1";
                    Ok(tx.execute(sql, [days * 86_400])?)
                })
                .unwrap();
        };
        age(80);
        // Opening it, with nothing new, counts.
        WORD.now(&ctx).unwrap();
        age(80);
        WORD.now(&ctx.at("/work/a")).unwrap();
        assert!(WORD.load(&ctx).is_some());
        age(80);
        WORD.now(&ctx.at("/work/b")).unwrap();
        assert!(WORD.load(&ctx).is_none());
    }
}
