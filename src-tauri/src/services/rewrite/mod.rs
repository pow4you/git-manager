//! Rewrite: everything that changes commits that exist: reshape, resplit, merge, redate, acting on
//! single commits, conflict checks before acting, and keeping work on a detached HEAD. See `README.md`.

pub mod commits;
pub mod detached;
pub mod merge;
pub mod patches;
pub mod precheck;
pub mod radar;
pub mod redate;
pub mod reshape;
pub mod resplit;
