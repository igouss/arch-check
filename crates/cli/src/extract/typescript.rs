use std::collections::BTreeSet;

use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::{FileAnalysis, is_allowed_test_read_path, is_covers_comment, is_source_dir_literal};

const HOST_GLOBAL_OBJECTS: &[&str] = &["process", "window", "document"];
const HOST_GLOBAL_CALLS: &[&str] = &["fetch", "setTimeout", "setInterval"];
const AMBIENT_MEMBER_OBJECTS: &[&str] = &["Date", "performance", "Math", "crypto", "process"];

pub fn analyze(rel_path: &str, content: &str, is_entry: bool, is_test: bool) -> FileAnalysis {
    let mut analysis = FileAnalysis::default();
    let mut parser = Parser::new();
    let is_tsx = rel_path.ends_with(".tsx") || rel_path.ends_with(".jsx");
    let lang = if is_tsx {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    if parser.set_language(&lang.into()).is_err() {
        return analysis;
    }
    let Some(tree) = parser.parse(content, None) else {
        return analysis;
    };
    let root = tree.root_node();
    let src = content.as_bytes();

    if is_entry {
        analysis.export_count = count_public_exports(root);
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

fn strip_quotes(raw: &str) -> &str {
    raw.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_matches('`')
}

fn is_ts_doc_comment(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.starts_with("/**") && !trimmed.starts_with("/***") && trimmed != "/**/"
}

fn collect_string_literals(node: Node<'_>, src: &[u8], out: &mut Vec<String>) {
    match node.kind() {
        "string" | "template_string" => {
            out.push(strip_quotes(node_text(node, src)).to_owned());
            return;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_string_literals(child, src, out);
    }
}

fn subtree_has_ts_repo_anchor(node: Node<'_>, src: &[u8]) -> bool {
    match node.kind() {
        "meta_property" => return node_text(node, src).contains("import.meta"),
        "identifier" => {
            let name = node_text(node, src);
            if matches!(name, "__dirname" | "__filename") {
                return true;
            }
        }
        "call_expression" => {
            if let Some(func) = node.child_by_field_name("function") {
                let text: String = node_text(func, src)
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                if text == "process.cwd" {
                    return true;
                }
            }
        }
        "string" | "template_string" | "comment" | "regex" => return false,
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if subtree_has_ts_repo_anchor(child, src) {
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
        "string" | "template_string" | "comment" | "regex" => return false,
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
            "variable_declarator" => {
                if let (Some(name), Some(val)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("value"),
                ) && name.kind() == "identifier"
                    && subtree_has_ts_repo_anchor(val, src)
                {
                    let mut lits = Vec::new();
                    collect_string_literals(val, src, &mut lits);
                    if !lits.iter().any(|s| is_allowed_test_read_path(s)) {
                        out.insert(node_text(name, src).to_owned());
                    }
                }
            }
            "function_declaration" => {
                if let (Some(name), Some(body)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("body"),
                ) && subtree_has_ts_repo_anchor(body, src)
                {
                    let mut lits = Vec::new();
                    collect_string_literals(body, src, &mut lits);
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

fn direct_ts_path_literal(node: Node<'_>, src: &[u8]) -> Option<String> {
    match node.kind() {
        "string" | "template_string" => Some(strip_quotes(node_text(node, src)).to_owned()),
        "parenthesized_expression" => node
            .named_child(0)
            .and_then(|v| direct_ts_path_literal(v, src)),
        "new_expression" => {
            let ctor = node.child_by_field_name("constructor")?;
            if node_text(ctor, src).trim() == "URL" {
                let args = node.child_by_field_name("arguments")?;
                let first = args.named_child(0)?;
                direct_ts_path_literal(first, src)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn check_ts_test_read_call(
    node: Node<'_>,
    src: &[u8],
    rel_path: &str,
    repo_anchors: &BTreeSet<String>,
    out: &mut FileAnalysis,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let callee: String = node_text(func, src)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    let is_content_read = match func.kind() {
        "identifier" => matches!(
            callee.as_str(),
            "readFile" | "readFileSync" | "createReadStream" | "openSync"
        ),
        "member_expression" => {
            let prop = func
                .child_by_field_name("property")
                .map(|p| node_text(p, src))
                .unwrap_or("");
            let obj = func
                .child_by_field_name("object")
                .map(|o| node_text(o, src))
                .unwrap_or("");
            matches!(
                prop,
                "readFile" | "readFileSync" | "createReadStream" | "readTextFile"
            ) || (matches!(obj, "fs" | "promises" | "fsPromises")
                && matches!(prop, "open" | "openSync"))
                || (obj == "Bun" && prop == "file")
                || (obj == "Deno" && prop == "readFile")
        }
        _ => false,
    };

    let is_dir_read = match func.kind() {
        "identifier" => matches!(callee.as_str(), "readdir" | "readdirSync"),
        "member_expression" => {
            let prop = func
                .child_by_field_name("property")
                .map(|p| node_text(p, src))
                .unwrap_or("");
            matches!(prop, "readdir" | "readdirSync" | "readDir")
        }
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

    let anchored = subtree_has_ts_repo_anchor(first_arg, src)
        || subtree_references_ident(first_arg, src, repo_anchors);
    let direct_lit = direct_ts_path_literal(first_arg, src);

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
    } else if is_dir_read {
        let touches_source = lits.iter().any(|s| is_source_dir_literal(s));
        if (anchored && touches_source) || direct_lit.is_some() {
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
}

fn count_public_exports(root: Node<'_>) -> usize {
    let mut count = 0;
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        if child.kind() != "export_statement" {
            continue;
        }
        let mut inner = child.walk();
        let mut counted = false;
        for part in child.children(&mut inner) {
            if part.kind() == "export_clause" {
                let mut spec_cursor = part.walk();
                for spec in part.children(&mut spec_cursor) {
                    if spec.kind() == "export_specifier" {
                        count += 1;
                    }
                }
                counted = true;
            } else if matches!(part.kind(), "lexical_declaration" | "variable_declaration") {
                let mut decl_cursor = part.walk();
                let mut vars = 0;
                for decl in part.children(&mut decl_cursor) {
                    if decl.kind() == "variable_declarator" {
                        vars += 1;
                    }
                }
                count += vars.max(1);
                counted = true;
            }
        }
        if !counted {
            count += 1;
        }
    }
    count
}

fn record_import_specifier(spec: &str, line: usize, rel_path: &str, out: &mut FileAnalysis) {
    if spec.starts_with("./") || spec.starts_with("../") {
        out.local_imports.push(spec.to_owned());
    }
    if spec.starts_with("node:") {
        out.facts.push(SourceFact {
            kind: FactKind::HostImport,
            path: rel_path.to_owned(),
            line,
            detail: spec.to_owned(),
        });
    }
    out.facts.push(SourceFact {
        kind: FactKind::AmbientImport,
        path: rel_path.to_owned(),
        line,
        detail: spec.to_owned(),
    });
}

fn has_child_kind(node: Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|c| c.kind() == kind)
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
        "comment" => {
            let text = node_text(node, src);
            let line = line_of(node);
            for marker in ["@ts-ignore", "@ts-expect-error", "eslint-disable", "biome-ignore"] {
                if text.contains(marker) {
                    out.facts.push(SourceFact {
                        kind: FactKind::LintSuppression,
                        path: rel_path.to_owned(),
                        line,
                        detail: marker.to_owned(),
                    });
                }
            }
            if text.contains("@deprecated") || text.to_ascii_lowercase().contains("todo(compat)") {
                out.facts.push(SourceFact {
                    kind: FactKind::Deprecation,
                    path: rel_path.to_owned(),
                    line,
                    detail: String::from("@deprecated"),
                });
            }
            if !is_ts_doc_comment(text) && !(is_test && is_covers_comment(text)) {
                out.facts.push(SourceFact {
                    kind: FactKind::ImplComment,
                    path: rel_path.to_owned(),
                    line,
                    detail: String::from("comment"),
                });
            }
            return;
        }
        "string" | "template_string" | "regex" => return,
        "import_statement" | "export_statement" => {
            if let Some(source) = node.child_by_field_name("source") {
                let spec = strip_quotes(node_text(source, src));
                if !spec.is_empty() {
                    record_import_specifier(spec, line_of(source), rel_path, out);
                }
            }
        }
        "predefined_type" => {
            if node_text(node, src).trim() == "any" {
                out.facts.push(SourceFact {
                    kind: FactKind::UnsafeEscape,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("any"),
                });
            }
        }
        "type_identifier" => {
            if node_text(node, src).trim() == "Promise" {
                out.facts.push(SourceFact {
                    kind: FactKind::AsyncConstruct,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("Promise"),
                });
            }
        }
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition" => {
            if has_child_kind(node, "async") {
                out.facts.push(SourceFact {
                    kind: FactKind::AsyncConstruct,
                    path: rel_path.to_owned(),
                    line: line_of(node),
                    detail: String::from("async"),
                });
            }
        }
        "await_expression" => {
            out.facts.push(SourceFact {
                kind: FactKind::AsyncConstruct,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail: String::from("await"),
            });
        }
        "member_expression" => {
            if let (Some(obj), Some(prop)) = (
                node.child_by_field_name("object"),
                node.child_by_field_name("property"),
            ) && obj.kind() == "identifier"
            {
                let obj_name = node_text(obj, src);
                let prop_name = node_text(prop, src);
                let full = format!("{obj_name}.{prop_name}");
                let line = line_of(node);

                if obj_name == "console" {
                    out.facts.push(SourceFact {
                        kind: FactKind::ConsoleOutput,
                        path: rel_path.to_owned(),
                        line,
                        detail: full.clone(),
                    });
                }
                if HOST_GLOBAL_OBJECTS.contains(&obj_name) {
                    out.facts.push(SourceFact {
                        kind: FactKind::HostGlobal,
                        path: rel_path.to_owned(),
                        line,
                        detail: full.clone(),
                    });
                }
                if AMBIENT_MEMBER_OBJECTS.contains(&obj_name) {
                    out.facts.push(SourceFact {
                        kind: FactKind::AmbientRef,
                        path: rel_path.to_owned(),
                        line,
                        detail: full,
                    });
                }
            }
        }
        "call_expression" => {
            if is_test {
                check_ts_test_read_call(node, src, rel_path, repo_anchors, out);
            }
            if let Some(func) = node.child_by_field_name("function") {
                if func.kind() == "identifier" {
                    let name = node_text(func, src);
                    let line = line_of(func);
                    if HOST_GLOBAL_CALLS.contains(&name) {
                        out.facts.push(SourceFact {
                            kind: FactKind::HostGlobal,
                            path: rel_path.to_owned(),
                            line,
                            detail: format!("{name}()"),
                        });
                        out.facts.push(SourceFact {
                            kind: FactKind::AmbientRef,
                            path: rel_path.to_owned(),
                            line,
                            detail: name.to_owned(),
                        });
                    }
                    if name == "require"
                        && let Some(args) = node.child_by_field_name("arguments")
                        && let Some(first) = args.named_child(0)
                        && first.kind() == "string"
                    {
                        let spec = strip_quotes(node_text(first, src));
                        if !spec.is_empty() {
                            record_import_specifier(spec, line, rel_path, out);
                        }
                    }
                } else if func.kind() == "import"
                    && let Some(args) = node.child_by_field_name("arguments")
                    && let Some(first) = args.named_child(0)
                    && first.kind() == "string"
                {
                    let spec = strip_quotes(node_text(first, src));
                    if !spec.is_empty() {
                        record_import_specifier(spec, line_of(first), rel_path, out);
                    }
                }
            }
        }
        "new_expression" => {
            if let Some(ctor) = node.child_by_field_name("constructor")
                && ctor.kind() == "identifier"
            {
                let name = node_text(ctor, src);
                let line = line_of(node);
                if name == "Date" {
                    out.facts.push(SourceFact {
                        kind: FactKind::AmbientRef,
                        path: rel_path.to_owned(),
                        line,
                        detail: String::from("new Date"),
                    });
                } else if name == "WebSocket" {
                    out.facts.push(SourceFact {
                        kind: FactKind::HostGlobal,
                        path: rel_path.to_owned(),
                        line,
                        detail: String::from("WebSocket"),
                    });
                    out.facts.push(SourceFact {
                        kind: FactKind::AmbientRef,
                        path: rel_path.to_owned(),
                        line,
                        detail: String::from("WebSocket"),
                    });
                }
            }
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, src, rel_path, is_test, repo_anchors, out);
    }
}
