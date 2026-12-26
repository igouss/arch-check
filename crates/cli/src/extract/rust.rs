use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::FileAnalysis;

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

pub fn analyze(rel_path: &str, content: &str, is_entry: bool) -> FileAnalysis {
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

    visit(root, src, rel_path, &mut analysis);
    analysis
}

fn node_text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn line_of(node: Node<'_>) -> usize {
    node.start_position().row + 1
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

fn visit(node: Node<'_>, src: &[u8], rel_path: &str, out: &mut FileAnalysis) {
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
            let lower = node_text(node, src).to_ascii_lowercase();
            if lower.contains("todo(compat)") {
                out.facts.push(SourceFact {
                    kind: FactKind::Deprecation,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("TODO(compat)"),
                });
            }
            return;
        }
        "string_literal" | "raw_string_literal" | "char_literal" => return,
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, src, rel_path, out);
    }
}
