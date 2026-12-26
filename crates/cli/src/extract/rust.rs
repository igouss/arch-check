use std::collections::BTreeSet;

use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::{FileAnalysis, is_allowed_test_read_path, is_covers_comment};

const HOST_IMPORT_PREFIXES: &[&str] = &[
    "std::fs",
    "std::net",
    "std::env",
    "std::process",
    "std::time",
    "std::io",
    "tokio::fs",
    "tokio::net",
    "tokio::process",
    "tokio::time",
];

const CONSOLE_MACROS: &[&str] = &["println", "eprintln", "print", "eprint", "dbg"];

pub fn analyze(rel_path: &str, content: &str, is_entry: bool, is_test: bool) -> FileAnalysis {
    let mut analysis = FileAnalysis::default();
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .is_err()
    {
        return analysis;
    }
    let Some(tree) = parser.parse(content, None) else {
        return analysis;
    };
    let root = tree.root_node();
    let src = content.as_bytes();

    if is_entry {
        analysis.export_count = count_public_exports(root, src);
    }

    let repo_anchors = if is_test {
        collect_repo_anchors(root, src)
    } else {
        BTreeSet::new()
    };

    visit(root, src, rel_path, is_test, &repo_anchors, &mut analysis);
    analysis
}

fn node_text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn line_of(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

fn is_rust_doc_comment(kind: &str, raw: &str) -> bool {
    let trimmed = raw.trim();
    match kind {
        "line_comment" => {
            (trimmed.starts_with("///") && !trimmed.starts_with("////"))
                || trimmed.starts_with("//!")
        }
        "block_comment" => {
            (trimmed.starts_with("/**") && !trimmed.starts_with("/***") && trimmed != "/**/")
                || trimmed.starts_with("/*!")
        }
        _ => false,
    }
}

fn unquote_rust_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('r') {
        let hashes = rest.bytes().take_while(|&b| b == b'#').count();
        let body = &rest[hashes..];
        if let Some(inner) = body.strip_prefix('"') {
            let suffix = format!("\"{}", "#".repeat(hashes));
            if let Some(stripped) = inner.strip_suffix(&suffix) {
                return stripped.to_owned();
            }
        }
    }
    trimmed.trim_matches('"').to_owned()
}

fn collect_string_literals(node: Node<'_>, src: &[u8], out: &mut Vec<String>) {
    match node.kind() {
        "string_literal" | "raw_string_literal" => {
            out.push(unquote_rust_string(node_text(node, src)));
            return;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_string_literals(child, src, out);
    }
}

fn subtree_has_rust_repo_anchor(node: Node<'_>, src: &[u8]) -> bool {
    match node.kind() {
        "macro_invocation" => {
            if let Some(mac) = node.child_by_field_name("macro") {
                let name = compact_path(node_text(mac, src));
                let leaf = name.rsplit("::").next().unwrap_or(name.as_str());
                if leaf == "file" {
                    return true;
                }
                if matches!(leaf, "env" | "option_env") {
                    let mut lits = Vec::new();
                    collect_string_literals(node, src, &mut lits);
                    if lits
                        .iter()
                        .any(|s| s == "CARGO_MANIFEST_DIR" || s == "CARGO_WORKSPACE_DIR")
                    {
                        return true;
                    }
                }
            }
        }
        "call_expression" => {
            if let Some(func) = node.child_by_field_name("function") {
                let raw = compact_path(node_text(func, src));
                if raw == "current_dir" || raw.ends_with("::current_dir") {
                    return true;
                }
            }
        }
        "string_literal" | "raw_string_literal" | "line_comment" | "block_comment" => {
            return false;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if subtree_has_rust_repo_anchor(child, src) {
            return true;
        }
    }
    false
}

fn subtree_references_ident(node: Node<'_>, src: &[u8], targets: &BTreeSet<String>) -> bool {
    if targets.is_empty() {
        return false;
    }
    match node.kind() {
        "identifier" => return targets.contains(node_text(node, src)),
        "string_literal" | "raw_string_literal" | "line_comment" | "block_comment" => {
            return false;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if subtree_references_ident(child, src, targets) {
            return true;
        }
    }
    false
}

fn collect_repo_anchors(root: Node<'_>, src: &[u8]) -> BTreeSet<String> {
    let mut anchors = BTreeSet::new();
    fn walk(node: Node<'_>, src: &[u8], out: &mut BTreeSet<String>) {
        match node.kind() {
            "function_item" => {
                if let (Some(name), Some(body)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("body"),
                ) && subtree_has_rust_repo_anchor(body, src)
                {
                    let mut lits = Vec::new();
                    collect_string_literals(body, src, &mut lits);
                    if !lits.iter().any(|s| is_allowed_test_read_path(s)) {
                        out.insert(node_text(name, src).to_owned());
                    }
                }
            }
            "let_declaration" => {
                if let (Some(pat), Some(val)) = (
                    node.child_by_field_name("pattern"),
                    node.child_by_field_name("value"),
                ) && pat.kind() == "identifier"
                    && subtree_has_rust_repo_anchor(val, src)
                {
                    let mut lits = Vec::new();
                    collect_string_literals(val, src, &mut lits);
                    if !lits.iter().any(|s| is_allowed_test_read_path(s)) {
                        out.insert(node_text(pat, src).to_owned());
                    }
                }
            }
            "const_item" | "static_item" => {
                if let (Some(name), Some(val)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("value"),
                ) && subtree_has_rust_repo_anchor(val, src)
                {
                    let mut lits = Vec::new();
                    collect_string_literals(val, src, &mut lits);
                    if !lits.iter().any(|s| is_allowed_test_read_path(s)) {
                        out.insert(node_text(name, src).to_owned());
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            walk(child, src, out);
        }
    }
    walk(root, src, &mut anchors);
    anchors
}

fn direct_path_literal(node: Node<'_>, src: &[u8]) -> Option<String> {
    match node.kind() {
        "string_literal" | "raw_string_literal" => Some(unquote_rust_string(node_text(node, src))),
        "reference_expression" => node
            .child_by_field_name("value")
            .and_then(|v| direct_path_literal(v, src)),
        "parenthesized_expression" => node
            .named_child(0)
            .and_then(|v| direct_path_literal(v, src)),
        "call_expression" => {
            let func = node.child_by_field_name("function")?;
            let raw = compact_path(node_text(func, src));
            if raw.ends_with("Path::new") || raw.ends_with("PathBuf::from") {
                let args = node.child_by_field_name("arguments")?;
                let first = args.named_child(0)?;
                direct_path_literal(first, src)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn check_rust_test_read_call(
    node: Node<'_>,
    src: &[u8],
    rel_path: &str,
    repo_anchors: &BTreeSet<String>,
    out: &mut FileAnalysis,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let func_kind = func.kind();
    let callee = compact_path(node_text(func, src));

    let is_content_read = match func_kind {
        "scoped_identifier" => {
            callee.ends_with("fs::read_to_string")
                || callee.ends_with("fs::read")
                || callee.ends_with("File::open")
        }
        "identifier" => callee == "read_to_string",
        "field_expression" => {
            callee.ends_with(".open") && callee.contains("OpenOptions")
        }
        _ => false,
    };
    let is_dir_read = match func_kind {
        "scoped_identifier" => callee.ends_with("fs::read_dir"),
        "identifier" => callee == "read_dir",
        _ => false,
    };

    if !is_content_read && !is_dir_read {
        return;
    }
    let Some(args) = node.child_by_field_name("arguments") else {
        return;
    };
    let Some(first_arg) = args.named_child(0) else {
        return;
    };

    let mut lits = Vec::new();
    collect_string_literals(first_arg, src, &mut lits);
    if lits.iter().any(|s| is_allowed_test_read_path(s)) {
        return;
    }

    let anchored = subtree_has_rust_repo_anchor(first_arg, src)
        || subtree_references_ident(first_arg, src, repo_anchors);
    let direct_lit = direct_path_literal(first_arg, src);

    if is_content_read {
        if anchored || direct_lit.is_some() {
            let detail = direct_lit
                .map(|p| format!("{callee}(\"{p}\")"))
                .unwrap_or(callee);
            out.facts.push(SourceFact {
                kind: FactKind::TestReadsRepo,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail,
            });
        }
    } else if is_dir_read && (anchored || direct_lit.is_some()) {
        let detail = direct_lit
            .map(|p| format!("{callee}(\"{p}\")"))
            .unwrap_or(callee);
        out.facts.push(SourceFact {
            kind: FactKind::TestReadsRepo,
            path: rel_path.to_owned(),
            line: line_of(node),
            detail,
        });
    }
}

fn has_strict_pub_visibility(node: Node<'_>, src: &[u8]) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "visibility_modifier" {
            return node_text(child, src).trim() == "pub";
        }
    }
    false
}

fn count_use_tree_items(node: Node<'_>, src: &[u8]) -> usize {
    match node.kind() {
        "use_list" => {
            let mut total = 0;
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                total += count_use_tree_items(child, src);
            }
            total
        }
        "scoped_use_list" => {
            if let Some(list) = node.child_by_field_name("list") {
                count_use_tree_items(list, src)
            } else {
                1
            }
        }
        "use_as_clause" | "scoped_identifier" | "identifier" | "use_wildcard" => 1,
        _ => {
            let mut cursor = node.walk();
            let mut found = 0;
            for child in node.named_children(&mut cursor) {
                found += count_use_tree_items(child, src);
            }
            if found == 0 && !node_text(node, src).trim().is_empty() {
                1
            } else {
                found
            }
        }
    }
}

fn count_public_exports(root: Node<'_>, src: &[u8]) -> usize {
    let mut count = 0;
    let mut cursor = root.walk();
    let mut next_is_macro_export = false;

    for child in root.children(&mut cursor) {
        match child.kind() {
            "attribute_item" => {
                if node_text(child, src).contains("macro_export") {
                    next_is_macro_export = true;
                }
            }
            "macro_definition" => {
                if next_is_macro_export {
                    count += 1;
                }
                next_is_macro_export = false;
            }
            "use_declaration" => {
                next_is_macro_export = false;
                if has_strict_pub_visibility(child, src) {
                    if let Some(arg) = child.child_by_field_name("argument") {
                        count += count_use_tree_items(arg, src);
                    } else {
                        count += 1;
                    }
                }
            }
            "function_item"
            | "struct_item"
            | "enum_item"
            | "trait_item"
            | "type_item"
            | "const_item"
            | "static_item"
            | "mod_item"
            | "union_item" => {
                next_is_macro_export = false;
                if has_strict_pub_visibility(child, src) {
                    count += 1;
                }
            }
            "line_comment" | "block_comment" => {}
            _ => {
                next_is_macro_export = false;
            }
        }
    }
    count
}

fn collect_use_paths(node: Node<'_>, src: &[u8], prefix: &str, out: &mut Vec<String>) {
    match node.kind() {
        "scoped_use_list" => {
            let sub_prefix = match node.child_by_field_name("path") {
                Some(p) => join_rust_path(prefix, &compact_path(node_text(p, src))),
                None => prefix.to_owned(),
            };
            if let Some(list) = node.child_by_field_name("list") {
                collect_use_paths(list, src, &sub_prefix, out);
            }
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_use_paths(child, src, prefix, out);
            }
        }
        "use_as_clause" => {
            if let Some(path) = node.child_by_field_name("path") {
                collect_use_paths(path, src, prefix, out);
            }
        }
        "scoped_identifier" | "identifier" | "crate" | "super" | "self" => {
            let text = compact_path(node_text(node, src));
            if text == "self" {
                if !prefix.is_empty() {
                    out.push(prefix.to_owned());
                }
            } else {
                out.push(join_rust_path(prefix, &text));
            }
        }
        "use_wildcard" => {
            if !prefix.is_empty() {
                out.push(prefix.to_owned());
            } else {
                let text = compact_path(node_text(node, src));
                let trimmed = text.trim_end_matches("::*");
                if !trimmed.is_empty() {
                    out.push(trimmed.to_owned());
                }
            }
        }
        _ => {}
    }
}

fn compact_path(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_whitespace()).collect()
}

fn join_rust_path(prefix: &str, seg: &str) -> String {
    if prefix.is_empty() {
        seg.to_owned()
    } else if seg.is_empty() {
        prefix.to_owned()
    } else {
        format!("{prefix}::{seg}")
    }
}

fn is_cfg_test_attr(compact: &str) -> bool {
    let Some(inner) = compact
        .strip_prefix("#[cfg(")
        .and_then(|s| s.strip_suffix(")]"))
    else {
        return false;
    };
    if inner.contains("not(test)") {
        return false;
    }
    inner
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|tok| tok == "test")
}

fn visit(
    node: Node<'_>,
    src: &[u8],
    rel_path: &str,
    is_test: bool,
    repo_anchors: &BTreeSet<String>,
    out: &mut FileAnalysis,
) {
    match node.kind() {
        "inner_attribute_item" | "attribute_item" => {
            let text = node_text(node, src);
            let compact = compact_path(text);
            if node.kind() == "inner_attribute_item" && compact == "#![no_std]" {
                out.has_no_std = true;
            }
            if compact.starts_with("#[allow(")
                || compact.starts_with("#![allow(")
                || compact.starts_with("#[expect(")
                || compact.starts_with("#![expect(")
            {
                out.facts.push(SourceFact {
                    kind: FactKind::LintSuppression,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: text.trim().to_owned(),
                });
            }
            if compact.starts_with("#[deprecated") || compact.starts_with("#![deprecated") {
                out.facts.push(SourceFact {
                    kind: FactKind::Deprecation,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: text.trim().to_owned(),
                });
            }
            if is_cfg_test_attr(&compact) {
                out.facts.push(SourceFact {
                    kind: FactKind::InlineTest,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: text.trim().to_owned(),
                });
            }
            return;
        }
        "extern_crate_declaration" => {
            if let Some(name) = node.child_by_field_name("name")
                && node_text(name, src).trim() == "std"
            {
                out.has_extern_std = true;
            }
        }
        "use_declaration" => {
            if let Some(arg) = node.child_by_field_name("argument") {
                let mut paths = Vec::new();
                collect_use_paths(arg, src, "", &mut paths);
                let line = line_of(node);
                for p in paths {
                    if p.starts_with("crate::") || p.starts_with("super::") {
                        out.local_imports.push(p.clone());
                    }
                    if HOST_IMPORT_PREFIXES
                        .iter()
                        .any(|prefix| p == *prefix || p.starts_with(&format!("{prefix}::")))
                    {
                        out.facts.push(SourceFact {
                            kind: FactKind::HostImport,
                            path: rel_path.to_owned(),
                            line,
                            detail: p.clone(),
                        });
                    }
                    out.facts.push(SourceFact {
                        kind: FactKind::AmbientImport,
                        path: rel_path.to_owned(),
                        line,
                        detail: p,
                    });
                }
            }
            return;
        }
        "unsafe_block" => {
            out.facts.push(SourceFact {
                kind: FactKind::UnsafeEscape,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: String::from("unsafe"),
            });
        }
        "function_modifiers" => {
            let text = node_text(node, src);
            if text.split_whitespace().any(|w| w == "unsafe") {
                out.facts.push(SourceFact {
                    kind: FactKind::UnsafeEscape,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("unsafe fn"),
                });
            }
            if text.split_whitespace().any(|w| w == "async") {
                out.facts.push(SourceFact {
                    kind: FactKind::AsyncConstruct,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("async fn"),
                });
            }
        }
        "trait_item" | "impl_item" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "unsafe" {
                    out.facts.push(SourceFact {
                        kind: FactKind::UnsafeEscape,
                        path: rel_path.to_owned(),
                        line: line_of(child),
                        detail: format!("unsafe {}", node.kind()),
                    });
                }
            }
        }
        "async_block" => {
            out.facts.push(SourceFact {
                kind: FactKind::AsyncConstruct,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: String::from("async"),
            });
        }
        "await_expression" => {
            out.facts.push(SourceFact {
                kind: FactKind::AsyncConstruct,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: String::from(".await"),
            });
        }
        "call_expression" => {
            if is_test {
                check_rust_test_read_call(node, src, rel_path, repo_anchors, out);
            }
        }
        "macro_invocation" => {
            if let Some(mac) = node.child_by_field_name("macro") {
                let raw = compact_path(node_text(mac, src));
                let leaf = raw.rsplit("::").next().unwrap_or(raw.as_str());
                if CONSOLE_MACROS.contains(&leaf) {
                    out.facts.push(SourceFact {
                        kind: FactKind::ConsoleOutput,
                        path: rel_path.to_owned(),
                        line: line_of(node),
                        detail: format!("{raw}!"),
                    });
                }
                if is_test && matches!(leaf, "include_str" | "include_bytes") {
                    let mut lits = Vec::new();
                    collect_string_literals(node, src, &mut lits);
                    let allowed = !lits.is_empty()
                        && lits.iter().all(|s| is_allowed_test_read_path(s));
                    if !allowed {
                        let target = lits.first().cloned().unwrap_or_default();
                        out.facts.push(SourceFact {
                            kind: FactKind::TestReadsRepo,
                            path: rel_path.to_owned(),
                            line: line_of(node),
                            detail: format!("{raw}!(\"{target}\")"),
                        });
                    }
                }
            }
        }
        "scoped_identifier" | "scoped_type_identifier" => {
            let parent_is_scoped = node
                .parent()
                .is_some_and(|p| matches!(p.kind(), "scoped_identifier" | "scoped_type_identifier"));
            if !parent_is_scoped {
                let path = compact_path(node_text(node, src));
                let line = line_of(node);
                if HOST_IMPORT_PREFIXES
                    .iter()
                    .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}::")))
                {
                    out.facts.push(SourceFact {
                        kind: FactKind::HostGlobal,
                        path: rel_path.to_owned(),
                        line,
                        detail: path.clone(),
                    });
                }
                out.facts.push(SourceFact {
                    kind: FactKind::AmbientRef,
                    path: rel_path.to_owned(),
                    line,
                    detail: path,
                });
            }
        }
        "line_comment" | "block_comment" => {
            let raw = node_text(node, src);
            let lower = raw.to_ascii_lowercase();
            let line = line_of(node);
            if lower.contains("todo(compat)") {
                out.facts.push(SourceFact {
                    kind: FactKind::Deprecation,
                    path: rel_path.to_owned(),
                    line,
                    detail: String::from("TODO(compat)"),
                });
            }
            if !is_rust_doc_comment(node.kind(), raw) && !(is_test && is_covers_comment(raw)) {
                out.facts.push(SourceFact {
                    kind: FactKind::ImplComment,
                    path: rel_path.to_owned(),
                    line,
                    detail: String::from("comment"),
                });
            }
            return;
        }
        "string_literal" | "raw_string_literal" | "char_literal" => return,
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, src, rel_path, is_test, repo_anchors, out);
    }
}
