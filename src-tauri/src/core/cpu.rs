//! Threads for heavy computing (backend rework, step 5): laying out the graph, and reading the
//! code of changed files for commit suggestions. There are only as many as the computer has
//! cores to spare, however many commands are waiting, so the window stays smooth. Git and the
//! network do not belong here: waiting for them would keep a core idle.
//!
//! [`RepoCtx::compute`](crate::core::repo_ctx::RepoCtx::compute) runs something here; inside it,
//! rayon's `par_iter` spreads the work over all of them.

use rayon::ThreadPool;

/// The threads, the same ones for the whole app (in [`Shared`](crate::core::shared::Shared)).
pub struct Cpu(ThreadPool);

/// Half the cores, so that git and the window have the rest.
fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(2, |n| n.get() / 2)
        .clamp(2, 8)
}

impl Default for Cpu {
    fn default() -> Self {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads())
            .thread_name(|i| format!("cpu-{i}"))
            .build()
            .expect("the system starts threads");
        Self(pool)
    }
}

impl Cpu {
    /// Run `work` on these threads and wait for it. A panic in it is passed on.
    pub fn run<T: Send>(&self, work: impl FnOnce() -> T + Send) -> T {
        self.0.install(work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;

    #[test]
    fn work_runs_on_its_threads_in_order_and_panics_come_back() {
        let cpu = Cpu::default();
        let names: Vec<(usize, String)> = cpu.run(|| {
            (0..100)
                .into_par_iter()
                .map(|i| (i, std::thread::current().name().unwrap_or("").to_string()))
                .collect()
        });
        assert!(names.iter().enumerate().all(|(n, (i, _))| n == *i));
        assert!(names.iter().all(|(_, name)| name.starts_with("cpu-")));
        let panicked =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cpu.run(|| panic!("oh"))));
        assert!(panicked.is_err());
        assert_eq!(cpu.run(|| 1), 1);
    }
}
