use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::FileAnalysis;

const HOST_GLOBAL_OBJECTS: &[&str] = &["process", "window", "document"];
const HOST_GLOBAL_CALLS: &[&str] = &["fetch", "setTimeout", "setInterval"];
const AMBIENT_MEMBER_OBJECTS: &[&str] = &["Date", "performance", "Math", "crypto", "process"];

pub fn analyze(rel_path: &str, content: &str, is_entry: bool) -> FileAnalysis {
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

    visit(root, src, rel_path, &mut analysis);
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

fn visit(node: Node<'_>, src: &[u8], rel_path: &str, out: &mut FileAnalysis) {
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
        visit(child, src, rel_path, out);
    }
}
