//! Worktrees: more than one checked-out folder of the same repository. See `README.md`.

#[expect(
    clippy::module_inception,
    reason = "the group's main file keeps its name until the group is converted"
)]
pub mod worktrees;
