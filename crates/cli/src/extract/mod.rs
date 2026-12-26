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

pub fn analyze_source(
    language: &Language,
    rel_path: &str,
    content: &str,
    is_entry: bool,
    external_extractors: &[external::ExternalExtractor],
) -> FileAnalysis {
    match language {
        Language::Rust => rust::analyze(rel_path, content, is_entry),
        Language::TypeScript => typescript::analyze(rel_path, content, is_entry),
        Language::Blood => blood::analyze(rel_path, content, is_entry),
        Language::Custom(name) => {
            if let Some(ext) = external_extractors
                .iter()
                .find(|e| e.language.eq_ignore_ascii_case(name))
            {
                external::run_extractor(ext, rel_path, content, is_entry)
            } else {
                FileAnalysis::default()
            }
        }
    }
}
