pub mod blood;
pub mod external;
pub mod rust;
pub mod typescript;

use arch_check_core::ir::{Language, SourceFact};

#[derive(Debug, Default)]
pub struct FileAnalysis {
    pub facts: Vec<SourceFact>,
    pub local_imports: Vec<String>,
    pub export_count: usize,
    pub has_no_std: bool,
    pub has_extern_std: bool,
}

pub fn is_covers_comment(raw: &str) -> bool {
    let inner = raw
        .trim()
        .trim_start_matches("///")
        .trim_start_matches("//!")
        .trim_start_matches("//")
        .trim_start_matches("/**")
        .trim_start_matches("/*!")
        .trim_start_matches("/*")
        .trim_end_matches("*/")
        .trim();
    inner.starts_with("covers:")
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
        || norm.ends_with(".blood")
        || norm.ends_with(".md")
        || norm.ends_with(".toml")
}

pub fn analyze_source(
    language: &Language,
    rel_path: &str,
    content: &str,
    is_entry: bool,
    is_test: bool,
    external_extractors: &[external::ExternalExtractor],
) -> FileAnalysis {
    match language {
        Language::Rust => rust::analyze(rel_path, content, is_entry, is_test),
        Language::TypeScript => typescript::analyze(rel_path, content, is_entry, is_test),
        Language::Blood => blood::analyze(rel_path, content, is_entry, is_test),
        Language::Custom(name) => {
            if let Some(ext) = external_extractors
                .iter()
                .find(|e| e.language.eq_ignore_ascii_case(name))
            {
                external::run_extractor(ext, rel_path, content, is_entry, is_test)
            } else {
                FileAnalysis::default()
            }
        }
    }
}
