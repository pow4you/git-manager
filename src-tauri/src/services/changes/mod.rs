//! Changes: the working tree's status and diffs, staging, rule-based commit messages, and the
//! commit engine in `engine/` (Suggest split), with the code reading it needs (`symbols`, `facts`). See `README.md`.

#[expect(
    clippy::module_inception,
    reason = "the group's main file keeps its name until the group is converted"
)]
pub mod changes;
pub mod engine;
pub mod facts;
pub mod suggest;
pub mod symbols;
