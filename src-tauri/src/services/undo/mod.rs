//! Undo: the undo and redo log, and the archive of what deleting would otherwise lose. See `README.md`.

pub mod archive;
#[expect(
    clippy::module_inception,
    reason = "the group's main file keeps its name until the group is converted"
)]
pub mod undo;
