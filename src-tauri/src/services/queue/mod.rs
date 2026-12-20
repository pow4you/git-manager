//! Queue: pushes and commits queued for a set time, and drip-feed pushes. See `README.md`.

#[expect(
    clippy::module_inception,
    reason = "the group's main file keeps its name until the group is converted"
)]
pub mod queue;
