use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::{FileAnalysis, is_allowed_test_read_path, is_covers_comment, is_source_dir_literal};

#[derive(Debug, Default)]
pub struct BloodPackageManifest {
    pub name: Option<String>,
    pub caps: Vec<String>,
    pub prod_deps: Vec<String>,
    pub dev_deps: Vec<String>,
}

fn parse_tree(content: &str) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_blood::LANGUAGE.into()).ok()?;
    parser.parse(content, None)
}

fn node_text<'a>(node: Node<'_>, src: &'a [u8]) -> &'a str {
    node.utf8_text(src).unwrap_or("")
}

fn line_of(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

fn strip_quotes(raw: &str) -> &str {
    raw.trim().trim_matches('"')
}

fn collect_list_items(node: Node<'_>, src: &[u8], out: &mut Vec<String>) {
    match node.kind() {
        "string" => {
            let val = strip_quotes(node_text(node, src));
            if !val.is_empty() {
                out.push(val.to_owned());
            }
            return;
        }
        "implicit_variant" => {
            let val = node_text(node, src).trim().trim_start_matches('.');
            if !val.is_empty() {
                out.push(val.to_owned());
            }
            return;
        }
        "identifier" | "raw_identifier" => {
            let val = node_text(node, src).trim();
            if !val.is_empty() {
                out.push(val.to_owned());
            }
            return;
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_list_items(child, src, out);
    }
}

fn extract_manifest_fields(content: &str) -> Vec<(String, Vec<String>, Option<String>)> {
    let Some(tree) = parse_tree(content) else {
        return Vec::new();
    };
    let root = tree.root_node();
    let src = content.as_bytes();
    let mut results = Vec::new();

    fn walk_manifest(
        node: Node<'_>,
        src: &[u8],
        out: &mut Vec<(String, Vec<String>, Option<String>)>,
    ) {
        if node.kind() == "field_initializer" {
            let Some(name_node) = node.child_by_field_name("name") else {
                return;
            };
            let Some(val_node) = node.child_by_field_name("value") else {
                return;
            };
            let key = node_text(name_node, src).trim().to_owned();
            let scalar = if val_node.kind() == "string"
                || val_node
                    .named_child(0)
                    .is_some_and(|c| c.kind() == "string")
            {
                Some(strip_quotes(node_text(val_node, src)).to_owned())
            } else {
                None
            };
            let mut items = Vec::new();
            collect_list_items(val_node, src, &mut items);
            out.push((key, items, scalar));
            return;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            walk_manifest(child, src, out);
        }
    }

    walk_manifest(root, src, &mut results);
    results
}

pub fn parse_package_manifest(content: &str) -> BloodPackageManifest {
    let mut manifest = BloodPackageManifest::default();
    for (key, items, scalar) in extract_manifest_fields(content) {
        match key.as_str() {
            "name" => {
                manifest.name = scalar.or_else(|| items.into_iter().next());
            }
            "caps" => manifest.caps = items,
            "deps" | "dependencies" => manifest.prod_deps = items,
            "dev_deps" | "dev_dependencies" => manifest.dev_deps = items,
            _ => {}
        }
    }
    manifest
}

pub fn parse_workspace_members(content: &str) -> Vec<String> {
    for (key, items, _) in extract_manifest_fields(content) {
        if key == "members" {
            return items;
        }
    }
    Vec::new()
}

pub fn analyze(rel_path: &str, content: &str, is_entry: bool, is_test: bool) -> FileAnalysis {
    let mut out = FileAnalysis::default();
    let Some(tree) = parse_tree(content) else {
        return out;
    };
    let root = tree.root_node();
    let src = content.as_bytes();

    if is_entry {
        out.export_count = count_public_exports(root, src);
    }

    visit(root, src, rel_path, is_test, &mut out);
    out
}

fn has_pub_visibility(node: Node<'_>, src: &[u8]) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "visibility" {
            return node_text(child, src).trim() == "pub";
        }
    }
    false
}

fn count_public_exports(root: Node<'_>, src: &[u8]) -> usize {
    let mut count = 0usize;
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        if matches!(
            child.kind(),
            "fn_item"
                | "struct_item"
                | "enum_item"
                | "const_item"
                | "type_item"
                | "service_item"
                | "bundle_item"
                | "layer_item"
                | "trait_item"
        ) && has_pub_visibility(child, src)
        {
            count += 1;
        }
    }
    count
}

fn has_direct_token(node: Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|c| c.kind() == kind)
}

fn compact_dotted(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_whitespace()).collect()
}

fn collect_blood_strings(node: Node<'_>, src: &[u8], out: &mut Vec<String>) {
    if matches!(node.kind(), "string" | "raw_string" | "block_string") {
        let val = strip_quotes(node_text(node, src));
        if !val.is_empty() {
            out.push(val.to_owned());
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_blood_strings(child, src, out);
    }
}

fn check_blood_test_read_call(
    node: Node<'_>,
    src: &[u8],
    rel_path: &str,
    out: &mut FileAnalysis,
) {
    let Some(callee_node) = node.named_child(0) else {
        return;
    };
    let callee = compact_dotted(node_text(callee_node, src));
    let leaf = callee.rsplit('.').next().unwrap_or(callee.as_str());

    let is_include = matches!(leaf, "include_str" | "include_bytes");
    let is_content_read = matches!(leaf, "read_to_string" | "read_file")
        || callee.ends_with("Fs.read")
        || callee.ends_with("Fs.open");
    let is_dir_read = leaf == "read_dir";

    if !is_include && !is_content_read && !is_dir_read {
        return;
    }

    let mut lits = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor).skip(1) {
        collect_blood_strings(child, src, &mut lits);
    }
    if !lits.is_empty() && lits.iter().all(|s| is_allowed_test_read_path(s)) {
        return;
    }

    if is_include {
        let target = lits.first().cloned().unwrap_or_default();
        out.facts.push(SourceFact {
            kind: FactKind::TestReadsRepo,
            path: rel_path.to_owned(),
            line: line_of(node),
            detail: format!("{callee}(\"{target}\")"),
        });
    } else if is_content_read {
        if let Some(target) = lits.first() {
            out.facts.push(SourceFact {
                kind: FactKind::TestReadsRepo,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: format!("{callee}(\"{target}\")"),
            });
        }
    } else if is_dir_read && lits.iter().any(|s| is_source_dir_literal(s)) {
        let target = lits.first().cloned().unwrap_or_default();
        out.facts.push(SourceFact {
            kind: FactKind::TestReadsRepo,
            path: rel_path.to_owned(),
            line: line_of(node),
            detail: format!("{callee}(\"{target}\")"),
        });
    }
}

fn visit(node: Node<'_>, src: &[u8], rel_path: &str, is_test: bool, out: &mut FileAnalysis) {
    match node.kind() {
        "string" | "raw_string" | "block_string" | "bytes_string" | "c_string" | "char" => return,
        "line_comment" | "doc_comment" => {
            let text = node_text(node, src);
            let line = line_of(node);
            if text.contains("@deprecated")
                || text.to_ascii_lowercase().contains("todo(compat)")
            {
                out.facts.push(SourceFact {
                    kind: FactKind::Deprecation,
                    path: rel_path.to_owned(),
                    line,
                    detail: String::from("@deprecated"),
                });
            }
            if node.kind() == "line_comment" && !(is_test && is_covers_comment(text)) {
                out.facts.push(SourceFact {
                    kind: FactKind::ImplComment,
                    path: rel_path.to_owned(),
                    line,
                    detail: String::from("comment"),
                });
            }
            return;
        }
        "attribute" => {
            let raw = node_text(node, src).trim();
            let name = raw
                .trim_start_matches('@')
                .split(['(', ' ', '\t'])
                .next()
                .unwrap_or("");
            match name {
                "allow" | "expect" => out.facts.push(SourceFact {
                    kind: FactKind::LintSuppression,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: format!("@{name}"),
                }),
                "deprecated" => out.facts.push(SourceFact {
                    kind: FactKind::Deprecation,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("@deprecated"),
                }),
                "test" => out.facts.push(SourceFact {
                    kind: FactKind::InlineTest,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("@test"),
                }),
                _ => {}
            }
            return;
        }
        "test_item" => {
            out.facts.push(SourceFact {
                kind: FactKind::InlineTest,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: String::from("test/prop item"),
            });
        }
        "call_expr" | "generic_call_expr" => {
            if is_test {
                check_blood_test_read_call(node, src, rel_path, out);
            }
        }
        "needs_clause" => {
            out.facts.push(SourceFact {
                kind: FactKind::HostImport,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: node_text(node, src).trim().to_owned(),
            });
        }
        "provide_expr" => {
            out.facts.push(SourceFact {
                kind: FactKind::HostGlobal,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: String::from("provide"),
            });
        }
        "service_item" | "fn_item" => {
            if has_direct_token(node, "extern") {
                out.facts.push(SourceFact {
                    kind: FactKind::UnsafeEscape,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("extern"),
                });
            }
        }
        "scope_expr" | "fork_expr" | "all_expr" | "race_expr" | "with_timeout_expr" => {
            out.facts.push(SourceFact {
                kind: FactKind::AsyncConstruct,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: node.kind().trim_end_matches("_expr").to_owned(),
            });
        }
        "member_expr" => {
            let parent_is_member = node
                .parent()
                .is_some_and(|p| p.kind() == "member_expr");
            if !parent_is_member {
                let full = compact_dotted(node_text(node, src));
                if let Some(after_sys) = full.strip_prefix("std.sys.") {
                    let line = line_of(node);
                    if after_sys == "Stdio" || after_sys.starts_with("Stdio.") {
                        out.facts.push(SourceFact {
                            kind: FactKind::ConsoleOutput,
                            path: rel_path.to_owned(),
                            line,
                            detail: full.clone(),
                        });
                    } else {
                        out.facts.push(SourceFact {
                            kind: FactKind::HostImport,
                            path: rel_path.to_owned(),
                            line,
                            detail: full.clone(),
                        });
                    }
                    out.facts.push(SourceFact {
                        kind: FactKind::AmbientRef,
                        path: rel_path.to_owned(),
                        line,
                        detail: full,
                    });
                }
            }
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, src, rel_path, is_test, out);
    }
}
