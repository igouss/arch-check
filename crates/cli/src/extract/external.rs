use std::io::Write;
use std::process::{Command, Stdio};

use arch_check_core::ir::SourceFact;
use serde::{Deserialize, Serialize};

use super::FileAnalysis;

#[derive(Debug, Clone, Deserialize)]
pub struct ExternalExtractor {
    pub language: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    pub command: Vec<String>,
}

#[derive(Serialize)]
struct ExtractorInput<'a> {
    path: &'a str,
    content: &'a str,
    is_entry: bool,
    is_test: bool,
}

#[derive(Deserialize, Default)]
struct ExtractorOutput {
    #[serde(default)]
    facts: Vec<SourceFact>,
    #[serde(default)]
    export_count: usize,
}

pub fn run_extractor(
    extractor: &ExternalExtractor,
    rel_path: &str,
    content: &str,
    is_entry: bool,
    is_test: bool,
) -> FileAnalysis {
    let Some((program, args)) = extractor.command.split_first() else {
        return FileAnalysis::default();
    };
    let Ok(payload) = serde_json::to_vec(&ExtractorInput {
        path: rel_path,
        content,
        is_entry,
        is_test,
    }) else {
        return FileAnalysis::default();
    };
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return FileAnalysis::default();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&payload);
    }
    let Ok(output) = child.wait_with_output() else {
        return FileAnalysis::default();
    };
    if !output.status.success() {
        return FileAnalysis::default();
    }
    let parsed: ExtractorOutput = serde_json::from_slice(&output.stdout).unwrap_or_default();
    FileAnalysis {
        facts: parsed.facts,
        local_imports: Vec::new(),
        export_count: parsed.export_count,
        has_no_std: false,
        has_extern_std: false,
    }
}
