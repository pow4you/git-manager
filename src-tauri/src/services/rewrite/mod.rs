//! Rewrite: everything that changes commits that exist: reshape, resplit, merge, redate, acting on
//! single commits, conflict checks and receipts before acting, what changed in the patches after, and keeping work on a detached HEAD. See `README.md`.

pub mod commits;
pub mod detached;
pub mod in_memory;
pub mod merge;
pub mod patches;
pub mod precheck;
pub mod radar;
pub mod receipt;
pub mod recordings;
pub mod redate;
pub mod reshape;
pub mod resplit;
pub mod restore_version;
