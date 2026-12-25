//! Checks that guard the whole backend: the layer rules, the tests against throwaway
//! repositories, `--bench`, which times opening a repository, and `--split-eval`, which scores the
//! split of uncommitted changes. See `README.md`.

pub mod bench;
pub mod split_eval;

#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod graph_scope_tests;
#[cfg(test)]
mod layer_rules;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod opening_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod stacks_tests;
#[cfg(test)]
mod surgery_tests;
#[cfg(test)]
pub mod test_git;
#[cfg(test)]
mod vaccine_tests;
