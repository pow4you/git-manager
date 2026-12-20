//! Branches: the list with tracking info, the rules for naming and the default branch, parent
//! branches to any depth, and Clean up. See `README.md`.

#[expect(
    clippy::module_inception,
    reason = "the group's main file keeps its name until the group is converted"
)]
pub mod branches;
pub mod branching;
pub mod cleanup;
pub mod nesting;
