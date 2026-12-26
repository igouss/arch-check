pub mod rust;
pub mod typescript;

use arch_check_core::ir::{Language, SourceFact};
use tree_sitter::Node;

#[derive(Debug, Default)]
pub struct FileAnalysis {
    pub facts: Vec<SourceFact>,
    pub local_imports: Vec<String>,
    pub has_no_std: bool,
    pub has_extern_std: bool,
}

pub(crate) fn node_text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

pub(crate) fn line_of(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

pub(crate) fn compact_ws(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_whitespace()).collect()
}

pub fn is_allowed_test_read_path(raw: &str) -> bool {
    let norm = raw.trim().replace('\\', "/");
    if norm.starts_with("/tmp/") || norm.starts_with("/var/tmp/") {
        return true;
    }
    norm.split('/')
        .any(|seg| seg == "fixtures" || seg == "target")
}

pub fn is_source_dir_literal(raw: &str) -> bool {
    let norm = raw.trim().replace('\\', "/");
    let first = norm.trim_start_matches("./").trim_start_matches("../");
    matches!(
        first.split('/').next().unwrap_or(""),
        "src" | "crates" | "packages" | "docs" | "spec" | "tests" | "test" | "foundations"
    ) || norm.ends_with(".rs")
        || norm.ends_with(".ts")
        || norm.ends_with(".tsx")
        || norm.ends_with(".js")
        || norm.ends_with(".mjs")
        || norm.ends_with(".md")
        || norm.ends_with(".toml")
}

pub fn analyze_source(
    language: Language,
    rel_path: &str,
    content: &str,
    is_test: bool,
) -> FileAnalysis {
    match language {
        Language::Rust => rust::analyze(rel_path, content, is_test),
        Language::TypeScript => typescript::analyze(rel_path, content, is_test),
    }
}
