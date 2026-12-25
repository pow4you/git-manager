//! What every service stands on: running git, a repository as the services see it and its own
//! state, what the services remember while the app runs, how far along work is, the app's databases, its log, and
//! masking secrets before anything is logged. See `README.md`.

pub mod cpu;
pub mod git;
pub mod lanes;
pub mod logging;
pub mod redact;
pub mod refs;
pub mod repo_ctx;
pub mod repo_state;
pub mod saved;
pub mod shared;
pub mod store;
pub mod telling;
pub mod touched;
