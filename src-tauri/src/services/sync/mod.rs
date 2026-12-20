//! Sync: pulling, updating from the default branch, stashes, fetching without a click, and
//! watching the open repository for changes made elsewhere. See `README.md`.

pub mod autosync;
#[expect(
    clippy::module_inception,
    reason = "the group's main file keeps its name until the group is converted"
)]
pub mod sync;
pub mod watch;
