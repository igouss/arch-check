#![no_std]
#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro
)]

extern crate alloc;

mod ambient;
mod graph;
pub mod ir;
pub mod rules;
mod source;

use alloc::vec::Vec;

pub use ambient::{merge_clippy_ambient, render_rust_ambient};
pub use rules::{Finding, Lint, LintConfig, LintLevel, lint_catalog};

#[must_use]
pub fn check_repo(repo: &ir::RepoSnapshot) -> Vec<Finding> {
    let mut raw = Vec::new();
    graph::check_graph(repo, &mut raw);
    source::check_sources(repo, &mut raw);

    let mut filtered = Vec::with_capacity(raw.len());
    for mut finding in raw {
        let level = repo.lint_config.level_for(finding.lint);
        if level != LintLevel::Allow {
            finding.level = level;
            filtered.push(finding);
        }
    }
    filtered
}
