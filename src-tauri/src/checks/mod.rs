//! Checks that guard the whole backend: the layer rules, the tests against throwaway
//! repositories, and `--bench`, which times opening a repository. See `README.md`.

pub mod bench;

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
pub mod test_git;
