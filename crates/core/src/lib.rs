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
mod docs;
mod graph;
pub mod ir;
mod rules;
mod source;

use alloc::vec::Vec;

pub use ambient::{merge_clippy_ambient, render_rust_ambient};
pub use rules::{Enforcement, Finding, RuleId, RuleInfo, rule_catalog};

#[must_use]
pub fn check_repo(repo: &ir::RepoSnapshot) -> Vec<Finding> {
    let mut findings = Vec::new();
    graph::check_graph(repo, &mut findings);
    source::check_sources(repo, &mut findings);
    docs::check_docs(repo, &mut findings);
    findings
}
