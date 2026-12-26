use std::collections::BTreeSet;

use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::{
    FileAnalysis, compact_ws, is_allowed_test_read_path, is_generated_source_or_manifest_path,
    is_read_fixture_or_resource_path, is_scratch_path, line_of, node_text,
};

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

#[derive(Default)]
struct TestIoScopes {
    repo_anchors: BTreeSet<String>,
    fixture_anchors: BTreeSet<String>,
    generated_source_vars: BTreeSet<String>,
}

pub fn analyze(rel_path: &str, content: &str, is_test: bool) -> FileAnalysis {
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

    let scopes = if is_test {
        collect_test_io_scopes(root, src)
    } else {
        TestIoScopes::default()
    };

    visit(root, src, rel_path, is_test, &scopes, &mut analysis);
    analysis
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
                let name = compact_ws(node_text(mac, src));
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
                let raw = compact_ws(node_text(func, src));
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

fn record_rust_binding_scope(
    name: &str,
    expr: Node<'_>,
    src: &[u8],
    scopes: &mut TestIoScopes,
) -> bool {
    let mut changed = false;
    let mut lits = Vec::new();
    collect_string_literals(expr, src, &mut lits);
    let has_fixture = lits.iter().any(|s| is_read_fixture_or_resource_path(s))
        || subtree_references_ident(expr, src, &scopes.fixture_anchors);
    let has_scratch = lits.iter().any(|s| is_scratch_path(s));

    if has_fixture && !has_scratch {
        changed |= scopes.fixture_anchors.insert(name.to_owned());
    }

    let has_repo = subtree_has_rust_repo_anchor(expr, src)
        || subtree_references_ident(expr, src, &scopes.repo_anchors);
    if has_repo && !has_fixture && !has_scratch {
        changed |= scopes.repo_anchors.insert(name.to_owned());
    }

    let has_gen_source = lits.iter().any(|s| is_generated_source_or_manifest_path(s))
        || subtree_references_ident(expr, src, &scopes.generated_source_vars);
    if has_gen_source && !has_fixture {
        changed |= scopes.generated_source_vars.insert(name.to_owned());
    }

    changed
}

fn collect_test_io_scopes(root: Node<'_>, src: &[u8]) -> TestIoScopes {
    let mut scopes = TestIoScopes::default();
    fn walk(node: Node<'_>, src: &[u8], scopes: &mut TestIoScopes) -> bool {
        let mut changed = false;
        match node.kind() {
            "function_item" => {
                if let (Some(name), Some(body)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("body"),
                ) {
                    changed |= record_rust_binding_scope(node_text(name, src), body, src, scopes);
                }
            }
            "let_declaration" => {
                if let (Some(pat), Some(val)) = (
                    node.child_by_field_name("pattern"),
                    node.child_by_field_name("value"),
                ) && pat.kind() == "identifier"
                {
                    changed |= record_rust_binding_scope(node_text(pat, src), val, src, scopes);
                }
            }
            "const_item" | "static_item" => {
                if let (Some(name), Some(val)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("value"),
                ) {
                    changed |= record_rust_binding_scope(node_text(name, src), val, src, scopes);
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            changed |= walk(child, src, scopes);
        }
        changed
    }

    for _ in 0..4 {
        if !walk(root, src, &mut scopes) {
            break;
        }
    }
    scopes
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
            let raw = compact_ws(node_text(func, src));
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

struct TestIoCtx<'a> {
    src: &'a [u8],
    rel_path: &'a str,
    scopes: &'a TestIoScopes,
}

fn check_rust_write_target(
    line: usize,
    target: Node<'_>,
    callee: &str,
    is_content_write: bool,
    ctx: &TestIoCtx<'_>,
    out: &mut FileAnalysis,
) {
    let mut lits = Vec::new();
    collect_string_literals(target, ctx.src, &mut lits);

    if is_content_write {
        if let Some(gen_lit) = lits.iter().find(|s| is_generated_source_or_manifest_path(s)) {
            out.facts.push(SourceFact {
                kind: FactKind::UnscopedTestIo,
                path: ctx.rel_path.to_owned(),
                line,
                detail: format!("{callee}(\"{gen_lit}\") generates source/manifest"),
            });
            return;
        }
        if subtree_references_ident(target, ctx.src, &ctx.scopes.generated_source_vars) {
            out.facts.push(SourceFact {
                kind: FactKind::UnscopedTestIo,
                path: ctx.rel_path.to_owned(),
                line,
                detail: format!("{callee} generates source/manifest"),
            });
            return;
        }
    }

    if lits.iter().any(|s| is_read_fixture_or_resource_path(s))
        || subtree_references_ident(target, ctx.src, &ctx.scopes.fixture_anchors)
    {
        out.facts.push(SourceFact {
            kind: FactKind::UnscopedTestIo,
            path: ctx.rel_path.to_owned(),
            line,
            detail: format!("{callee} mutates fixtures/resources"),
        });
        return;
    }

    if lits.iter().any(|s| is_scratch_path(s)) {
        return;
    }

    let anchored = subtree_has_rust_repo_anchor(target, ctx.src)
        || subtree_references_ident(target, ctx.src, &ctx.scopes.repo_anchors);
    let direct_lit = direct_path_literal(target, ctx.src);

    if anchored || direct_lit.is_some() {
        let detail = direct_lit
            .map(|p| format!("{callee}(\"{p}\")"))
            .unwrap_or_else(|| callee.to_owned());
        out.facts.push(SourceFact {
            kind: FactKind::UnscopedTestIo,
            path: ctx.rel_path.to_owned(),
            line,
            detail,
        });
    }
}

fn check_rust_test_io_call(
    node: Node<'_>,
    src: &[u8],
    rel_path: &str,
    scopes: &TestIoScopes,
    out: &mut FileAnalysis,
) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let callee = compact_ws(node_text(func, src));

    let open_options_write = func.kind() == "field_expression"
        && callee.ends_with(".open")
        && callee.contains("OpenOptions")
        && (callee.contains(".write(")
            || callee.contains(".create(")
            || callee.contains(".create_new(")
            || callee.contains(".append(")
            || callee.contains(".truncate("));

    let is_read = match func.kind() {
        "scoped_identifier" => {
            callee.ends_with("fs::read_to_string")
                || callee.ends_with("fs::read")
                || callee.ends_with("fs::read_dir")
                || callee.ends_with("File::open")
        }
        "identifier" => matches!(callee.as_str(), "read_to_string" | "read_dir"),
        "field_expression" => {
            callee.ends_with(".open") && callee.contains("OpenOptions") && !open_options_write
        }
        _ => false,
    };

    let is_content_write = open_options_write
        || (func.kind() == "scoped_identifier"
            && (callee.ends_with("fs::write")
                || callee.ends_with("File::create")
                || callee.ends_with("File::create_new")));

    let is_dir_mutation = match func.kind() {
        "scoped_identifier" => {
            callee.ends_with("fs::create_dir")
                || callee.ends_with("fs::create_dir_all")
                || callee.ends_with("fs::remove_file")
                || callee.ends_with("fs::remove_dir")
                || callee.ends_with("fs::remove_dir_all")
                || callee.ends_with("fs::set_permissions")
        }
        "identifier" => matches!(
            callee.as_str(),
            "create_dir" | "create_dir_all" | "remove_file" | "remove_dir" | "remove_dir_all"
        ),
        _ => false,
    };

    let is_copy_to_dest = func.kind() == "scoped_identifier"
        && (callee.ends_with("fs::copy")
            || callee.ends_with("fs::hard_link")
            || callee.ends_with("::symlink")
            || callee.ends_with("::symlink_file")
            || callee.ends_with("::symlink_dir"));

    let is_rename = func.kind() == "scoped_identifier" && callee.ends_with("fs::rename");

    if !is_read && !is_content_write && !is_dir_mutation && !is_copy_to_dest && !is_rename {
        return;
    }

    let Some(args) = node.child_by_field_name("arguments") else {
        return;
    };

    if is_read {
        let Some(first_arg) = args.named_child(0) else {
            return;
        };
        let mut lits = Vec::new();
        collect_string_literals(first_arg, src, &mut lits);
        if lits.iter().any(|s| is_allowed_test_read_path(s)) {
            return;
        }
        let anchored = subtree_has_rust_repo_anchor(first_arg, src)
            || subtree_references_ident(first_arg, src, &scopes.repo_anchors);
        let direct_lit = direct_path_literal(first_arg, src);

        if anchored || direct_lit.is_some() {
            let detail = direct_lit
                .map(|p| format!("{callee}(\"{p}\")"))
                .unwrap_or(callee);
            out.facts.push(SourceFact {
                kind: FactKind::UnscopedTestIo,
                path: rel_path.to_owned(),
                line: line_of(node),
                detail,
            });
        }
        return;
    }

    let line = line_of(node);
    let ctx = TestIoCtx {
        src,
        rel_path,
        scopes,
    };

    if is_content_write || is_dir_mutation {
        if let Some(first_arg) = args.named_child(0) {
            check_rust_write_target(line, first_arg, &callee, is_content_write, &ctx, out);
        }
    } else if is_copy_to_dest {
        if let Some(dest_arg) = args.named_child(1) {
            check_rust_write_target(line, dest_arg, &callee, false, &ctx, out);
        }
    } else if is_rename {
        if let Some(src_arg) = args.named_child(0) {
            check_rust_write_target(line, src_arg, &callee, false, &ctx, out);
        }
        if let Some(dest_arg) = args.named_child(1) {
            check_rust_write_target(line, dest_arg, &callee, false, &ctx, out);
        }
    }
}

fn collect_use_paths(node: Node<'_>, src: &[u8], prefix: &str, out: &mut Vec<String>) {
    match node.kind() {
        "scoped_use_list" => {
            let sub_prefix = match node.child_by_field_name("path") {
                Some(p) => join_rust_path(prefix, &compact_ws(node_text(p, src))),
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
            let text = compact_ws(node_text(node, src));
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
                let text = compact_ws(node_text(node, src));
                let trimmed = text.trim_end_matches("::*");
                if !trimmed.is_empty() {
                    out.push(trimmed.to_owned());
                }
            }
        }
        _ => {}
    }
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
    scopes: &TestIoScopes,
    out: &mut FileAnalysis,
) {
    match node.kind() {
        "inner_attribute_item" | "attribute_item" => {
            let text = node_text(node, src);
            let compact = compact_ws(text);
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
                    if is_test
                        && matches!(
                            p.as_str(),
                            "std::process::Command"
                                | "tokio::process::Command"
                                | "async_process::Command"
                                | "assert_cmd::Command"
                        )
                    {
                        out.facts.push(SourceFact {
                            kind: FactKind::TestSpawnsProcess,
                            path: rel_path.to_owned(),
                            line,
                            detail: p.clone(),
                        });
                    }
                    if HOST_IMPORT_PREFIXES
                        .iter()
                        .any(|prefix| p == *prefix || p.starts_with(&format!("{prefix}::")))
                    {
                        out.facts.push(SourceFact {
                            kind: FactKind::HostImport,
                            path: rel_path.to_owned(),
                            line,
                            detail: p,
                        });
                    }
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
                check_rust_test_io_call(node, src, rel_path, scopes, out);
                if let Some(func) = node.child_by_field_name("function") {
                    let callee = compact_ws(node_text(func, src));
                    if callee.ends_with("Command::new")
                        || callee.ends_with("Command::new_in")
                        || callee.ends_with("Command::cargo_bin")
                    {
                        out.facts.push(SourceFact {
                            kind: FactKind::TestSpawnsProcess,
                            path: rel_path.to_owned(),
                            line: line_of(node),
                            detail: callee,
                        });
                    }
                }
            }
        }
        "macro_invocation" => {
            if let Some(mac) = node.child_by_field_name("macro") {
                let raw = compact_ws(node_text(mac, src));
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
                            kind: FactKind::UnscopedTestIo,
                            path: rel_path.to_owned(),
                            line: line_of(node),
                            detail: format!("{raw}!(\"{target}\")"),
                        });
                    }
                }
                if is_test && matches!(leaf, "env" | "option_env") {
                    let mut lits = Vec::new();
                    collect_string_literals(node, src, &mut lits);
                    if let Some(bin_var) = lits.iter().find(|s| s.starts_with("CARGO_BIN_EXE_")) {
                        out.facts.push(SourceFact {
                            kind: FactKind::TestSpawnsProcess,
                            path: rel_path.to_owned(),
                            line: line_of(node),
                            detail: format!("{raw}!(\"{bin_var}\")"),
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
                let path = compact_ws(node_text(node, src));
                let line = line_of(node);
                if HOST_IMPORT_PREFIXES
                    .iter()
                    .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}::")))
                {
                    out.facts.push(SourceFact {
                        kind: FactKind::HostGlobal,
                        path: rel_path.to_owned(),
                        line,
                        detail: path,
                    });
                }
            }
        }
        "line_comment" | "block_comment" => {
            let raw = node_text(node, src);
            if raw.to_ascii_lowercase().contains("todo(compat)") {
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
        visit(child, src, rel_path, is_test, scopes, out);
    }
}
