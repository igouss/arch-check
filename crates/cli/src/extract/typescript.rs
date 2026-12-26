use std::collections::BTreeSet;

use arch_check_core::ir::{FactKind, SourceFact};
use tree_sitter::{Node, Parser};

use super::{
    FileAnalysis, compact_ws, is_allowed_test_read_path, is_generated_source_or_manifest_path,
    is_read_fixture_or_resource_path, is_scratch_path, is_source_dir_literal, line_of, node_text,
};

const HOST_GLOBAL_OBJECTS: &[&str] = &["process", "window", "document"];
const HOST_GLOBAL_CALLS: &[&str] = &["fetch", "setTimeout", "setInterval"];

#[derive(Default)]
struct TestIoScopes {
    repo_anchors: BTreeSet<String>,
    fixture_anchors: BTreeSet<String>,
    generated_source_vars: BTreeSet<String>,
}

pub fn analyze(rel_path: &str, content: &str, is_test: bool) -> FileAnalysis {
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

    let scopes = if is_test {
        collect_test_io_scopes(root, src)
    } else {
        TestIoScopes::default()
    };

    visit(root, src, rel_path, is_test, &scopes, &mut analysis);
    analysis
}

fn strip_quotes(raw: &str) -> &str {
    raw.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_matches('`')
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
            if let Some(func) = node.child_by_field_name("function")
                && compact_ws(node_text(func, src)) == "process.cwd"
            {
                return true;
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

fn record_ts_binding_scope(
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

    let has_repo = subtree_has_ts_repo_anchor(expr, src)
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
            "variable_declarator" => {
                if let (Some(name), Some(val)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("value"),
                ) && name.kind() == "identifier"
                {
                    changed |= record_ts_binding_scope(node_text(name, src), val, src, scopes);
                }
            }
            "function_declaration" => {
                if let (Some(name), Some(body)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("body"),
                ) {
                    changed |= record_ts_binding_scope(node_text(name, src), body, src, scopes);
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

fn is_ts_fs_receiver(obj: &str) -> bool {
    matches!(obj, "fs" | "fsp" | "promises" | "fsPromises" | "nodeFs")
        || obj.ends_with(".promises")
}

struct TestIoCtx<'a> {
    src: &'a [u8],
    rel_path: &'a str,
    scopes: &'a TestIoScopes,
}

fn check_ts_write_target(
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

    let anchored = subtree_has_ts_repo_anchor(target, ctx.src)
        || subtree_references_ident(target, ctx.src, &ctx.scopes.repo_anchors);
    let direct_lit = direct_ts_path_literal(target, ctx.src);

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

fn check_ts_test_io_call(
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

    let (prop, obj) = if func.kind() == "member_expression" {
        let p = func
            .child_by_field_name("property")
            .map(|n| node_text(n, src))
            .unwrap_or("");
        let o = func
            .child_by_field_name("object")
            .map(|n| compact_ws(node_text(n, src)))
            .unwrap_or_default();
        (p, o)
    } else {
        ("", String::new())
    };
    let fs_obj = is_ts_fs_receiver(&obj);

    let is_content_read = match func.kind() {
        "identifier" => matches!(
            callee.as_str(),
            "readFile" | "readFileSync" | "createReadStream" | "openSync"
        ),
        "member_expression" => {
            (fs_obj
                && matches!(
                    prop,
                    "readFile" | "readFileSync" | "createReadStream" | "open" | "openSync"
                ))
                || (obj == "Bun" && prop == "file")
                || (obj == "Deno"
                    && matches!(
                        prop,
                        "readFile" | "readFileSync" | "readTextFile" | "readTextFileSync"
                    ))
        }
        _ => false,
    };

    let is_dir_read = match func.kind() {
        "identifier" => matches!(callee.as_str(), "readdir" | "readdirSync"),
        "member_expression" => {
            (fs_obj && matches!(prop, "readdir" | "readdirSync"))
                || (obj == "Deno" && matches!(prop, "readDir" | "readDirSync"))
        }
        _ => false,
    };

    let is_content_write = match func.kind() {
        "identifier" => matches!(
            callee.as_str(),
            "writeFile" | "writeFileSync" | "appendFile" | "appendFileSync" | "createWriteStream"
        ),
        "member_expression" => {
            (fs_obj
                && matches!(
                    prop,
                    "writeFile"
                        | "writeFileSync"
                        | "appendFile"
                        | "appendFileSync"
                        | "createWriteStream"
                ))
                || (obj == "Bun" && prop == "write")
                || (obj == "Deno"
                    && matches!(
                        prop,
                        "writeFile" | "writeFileSync" | "writeTextFile" | "writeTextFileSync"
                    ))
        }
        _ => false,
    };

    let is_dir_mutation = match func.kind() {
        "identifier" => matches!(
            callee.as_str(),
            "mkdir"
                | "mkdirSync"
                | "rm"
                | "rmSync"
                | "unlink"
                | "unlinkSync"
                | "truncate"
                | "truncateSync"
                | "chmod"
                | "chmodSync"
        ),
        "member_expression" => {
            (fs_obj
                && matches!(
                    prop,
                    "mkdir"
                        | "mkdirSync"
                        | "rm"
                        | "rmSync"
                        | "unlink"
                        | "unlinkSync"
                        | "truncate"
                        | "truncateSync"
                        | "chmod"
                        | "chmodSync"
                ))
                || (obj == "Deno"
                    && matches!(prop, "mkdir" | "mkdirSync" | "remove" | "removeSync"))
        }
        _ => false,
    };

    let is_copy_to_dest = match func.kind() {
        "identifier" => matches!(
            callee.as_str(),
            "cp" | "cpSync" | "copyFile" | "copyFileSync" | "symlink" | "symlinkSync"
        ),
        "member_expression" => {
            fs_obj
                && matches!(
                    prop,
                    "cp" | "cpSync" | "copyFile" | "copyFileSync" | "symlink" | "symlinkSync"
                )
        }
        _ => false,
    };

    let is_rename = match func.kind() {
        "identifier" => matches!(callee.as_str(), "rename" | "renameSync"),
        "member_expression" => {
            (fs_obj || obj == "Deno") && matches!(prop, "rename" | "renameSync")
        }
        _ => false,
    };

    if !is_content_read
        && !is_dir_read
        && !is_content_write
        && !is_dir_mutation
        && !is_copy_to_dest
        && !is_rename
    {
        return;
    }

    let Some(args) = node.child_by_field_name("arguments") else {
        return;
    };

    if is_content_read || is_dir_read {
        let Some(first_arg) = args.named_child(0) else {
            return;
        };

        let mut lits = Vec::new();
        collect_string_literals(first_arg, src, &mut lits);
        if lits.iter().any(|s| is_allowed_test_read_path(s)) {
            return;
        }

        let anchored = subtree_has_ts_repo_anchor(first_arg, src)
            || subtree_references_ident(first_arg, src, &scopes.repo_anchors);
        let direct_lit = direct_ts_path_literal(first_arg, src);

        let should_flag = if is_content_read {
            anchored || direct_lit.is_some()
        } else {
            let touches_source = lits.iter().any(|s| is_source_dir_literal(s));
            (anchored && touches_source) || direct_lit.is_some()
        };

        if should_flag {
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
            check_ts_write_target(line, first_arg, &callee, is_content_write, &ctx, out);
        }
    } else if is_copy_to_dest {
        if let Some(dest_arg) = args.named_child(1) {
            check_ts_write_target(line, dest_arg, &callee, false, &ctx, out);
        }
    } else if is_rename {
        if let Some(src_arg) = args.named_child(0) {
            check_ts_write_target(line, src_arg, &callee, false, &ctx, out);
        }
        if let Some(dest_arg) = args.named_child(1) {
            check_ts_write_target(line, dest_arg, &callee, false, &ctx, out);
        }
    }
}

fn record_import_specifier(
    spec: &str,
    line: usize,
    rel_path: &str,
    is_test: bool,
    out: &mut FileAnalysis,
) {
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
    if is_test && matches!(spec, "node:child_process" | "child_process") {
        out.facts.push(SourceFact {
            kind: FactKind::TestSpawnsProcess,
            path: rel_path.to_owned(),
            line,
            detail: spec.to_owned(),
        });
    }
}

fn check_ts_test_spawn_call(node: Node<'_>, src: &[u8], rel_path: &str, out: &mut FileAnalysis) {
    let Some(func) = node.child_by_field_name("function") else {
        return;
    };
    let callee = compact_ws(node_text(func, src));
    let is_spawn = match func.kind() {
        "identifier" => matches!(
            callee.as_str(),
            "spawnSync" | "execSync" | "execFile" | "execFileSync"
        ),
        "member_expression" => {
            let prop = func
                .child_by_field_name("property")
                .map(|n| node_text(n, src))
                .unwrap_or("");
            let obj = func
                .child_by_field_name("object")
                .map(|n| compact_ws(node_text(n, src)))
                .unwrap_or_default();
            (matches!(obj.as_str(), "child_process" | "childProcess" | "cp")
                && matches!(
                    prop,
                    "spawn" | "spawnSync" | "exec" | "execSync" | "execFile" | "execFileSync" | "fork"
                ))
                || (obj == "Bun" && matches!(prop, "spawn" | "spawnSync"))
                || (obj == "Deno" && prop == "Command")
        }
        _ => false,
    };
    if is_spawn {
        out.facts.push(SourceFact {
            kind: FactKind::TestSpawnsProcess,
            path: rel_path.to_owned(),
            line: line_of(node),
            detail: callee,
        });
    }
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
    scopes: &TestIoScopes,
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
            return;
        }
        "string" | "template_string" | "regex" => return,
        "import_statement" | "export_statement" => {
            if let Some(source) = node.child_by_field_name("source") {
                let spec = strip_quotes(node_text(source, src));
                if !spec.is_empty() {
                    record_import_specifier(spec, line_of(source), rel_path, is_test, out);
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
                        detail: full,
                    });
                }
            }
        }
        "call_expression" => {
            if is_test {
                check_ts_test_io_call(node, src, rel_path, scopes, out);
                check_ts_test_spawn_call(node, src, rel_path, out);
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
                    }
                    if name == "require"
                        && let Some(args) = node.child_by_field_name("arguments")
                        && let Some(first) = args.named_child(0)
                        && first.kind() == "string"
                    {
                        let spec = strip_quotes(node_text(first, src));
                        if !spec.is_empty() {
                            record_import_specifier(spec, line, rel_path, is_test, out);
                        }
                    }
                } else if func.kind() == "import"
                    && let Some(args) = node.child_by_field_name("arguments")
                    && let Some(first) = args.named_child(0)
                    && first.kind() == "string"
                {
                    let spec = strip_quotes(node_text(first, src));
                    if !spec.is_empty() {
                        record_import_specifier(spec, line_of(first), rel_path, is_test, out);
                    }
                }
            }
        }
        "new_expression" => {
            if let Some(ctor) = node.child_by_field_name("constructor") {
                if ctor.kind() == "identifier" && node_text(ctor, src) == "WebSocket" {
                    out.facts.push(SourceFact {
                        kind: FactKind::HostGlobal,
                        path: rel_path.to_owned(),
                        line: line_of(node),
                        detail: String::from("WebSocket"),
                    });
                }
                if is_test && compact_ws(node_text(ctor, src)) == "Deno.Command" {
                    out.facts.push(SourceFact {
                        kind: FactKind::TestSpawnsProcess,
                        path: rel_path.to_owned(),
                        line: line_of(node),
                        detail: String::from("Deno.Command"),
                    });
                }
            }
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, src, rel_path, is_test, scopes, out);
    }
}
