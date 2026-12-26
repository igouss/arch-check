use arch_check_core::ir::{FactKind, SourceFact};

use super::FileAnalysis;

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Ident(String),
    At,
    Dot,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Comma,
    StringLit(String),
    Comment(String),
    Other(char),
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
}

fn tokenize(src: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let start = i;
            let comment_line = line;
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Comment(src[start..i].to_owned()),
                line: comment_line,
            });
            continue;
        }
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let start = i;
            let comment_line = line;
            i += 2;
            let mut depth = 1usize;
            while i + 1 < bytes.len() && depth > 0 {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Comment(src[start..i.min(bytes.len())].to_owned()),
                line: comment_line,
            });
            continue;
        }
        if ch == '"' {
            let lit_line = line;
            i += 1;
            let mut buf = String::new();
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c == '\\' && i + 1 < bytes.len() {
                    buf.push(bytes[i + 1] as char);
                    i += 2;
                    continue;
                }
                if c == '"' {
                    i += 1;
                    break;
                }
                if c == '\n' {
                    line += 1;
                }
                buf.push(c);
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::StringLit(buf),
                line: lit_line,
            });
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            let tok_line = line;
            i += 1;
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_alphanumeric() || c == '_' {
                    i += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Ident(src[start..i].to_owned()),
                line: tok_line,
            });
            continue;
        }
        let kind = match ch {
            '@' => TokenKind::At,
            '.' => TokenKind::Dot,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ':' => TokenKind::Colon,
            ',' => TokenKind::Comma,
            other => TokenKind::Other(other),
        };
        tokens.push(Token { kind, line });
        i += 1;
    }
    tokens
}

#[derive(Debug, Default)]
pub struct BloodPackageManifest {
    pub name: Option<String>,
    pub caps: Vec<String>,
    pub prod_deps: Vec<String>,
    pub dev_deps: Vec<String>,
}

pub fn parse_package_manifest(content: &str) -> BloodPackageManifest {
    let tokens: Vec<Token> = tokenize(content)
        .into_iter()
        .filter(|t| !matches!(t.kind, TokenKind::Comment(_)))
        .collect();
    let mut manifest = BloodPackageManifest::default();
    let mut i = 0usize;
    while i < tokens.len() {
        if let TokenKind::Ident(ref key) = tokens[i].kind
            && i + 1 < tokens.len()
            && tokens[i + 1].kind == TokenKind::Colon
        {
            match key.as_str() {
                "name" => {
                    if let Some(Token {
                        kind: TokenKind::StringLit(val),
                        ..
                    }) = tokens.get(i + 2)
                    {
                        manifest.name = Some(val.clone());
                    }
                }
                "caps" => {
                    manifest.caps = parse_bracket_list(&tokens, i + 2);
                }
                "deps" | "dependencies" => {
                    manifest.prod_deps = parse_bracket_list(&tokens, i + 2);
                }
                "dev_deps" | "dev_dependencies" => {
                    manifest.dev_deps = parse_bracket_list(&tokens, i + 2);
                }
                _ => {}
            }
        }
        i += 1;
    }
    manifest
}

pub fn parse_workspace_members(content: &str) -> Vec<String> {
    let tokens: Vec<Token> = tokenize(content)
        .into_iter()
        .filter(|t| !matches!(t.kind, TokenKind::Comment(_)))
        .collect();
    for i in 0..tokens.len() {
        if let TokenKind::Ident(ref key) = tokens[i].kind
            && key == "members"
            && tokens.get(i + 1).is_some_and(|t| t.kind == TokenKind::Colon)
        {
            return parse_bracket_list(&tokens, i + 2);
        }
    }
    Vec::new()
}

fn parse_bracket_list(tokens: &[Token], start: usize) -> Vec<String> {
    let mut out = Vec::new();
    if tokens.get(start).map(|t| &t.kind) != Some(&TokenKind::LBracket) {
        return out;
    }
    let mut i = start + 1;
    while i < tokens.len() {
        match &tokens[i].kind {
            TokenKind::RBracket => break,
            TokenKind::StringLit(s) => out.push(s.clone()),
            TokenKind::Dot => {
                if let Some(Token {
                    kind: TokenKind::Ident(ident),
                    ..
                }) = tokens.get(i + 1)
                {
                    out.push(ident.clone());
                    i += 1;
                }
            }
            TokenKind::Ident(ident) => out.push(ident.clone()),
            TokenKind::At
            | TokenKind::LBrace
            | TokenKind::RBrace
            | TokenKind::LBracket
            | TokenKind::Colon
            | TokenKind::Comma
            | TokenKind::Comment(_)
            | TokenKind::Other(_) => {}
        }
        i += 1;
    }
    out
}

pub fn analyze(rel_path: &str, content: &str, is_entry: bool) -> FileAnalysis {
    let mut out = FileAnalysis::default();
    let tokens = tokenize(content);
    let mut brace_depth = 0usize;

    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        match &tok.kind {
            TokenKind::LBrace => brace_depth += 1,
            TokenKind::RBrace => brace_depth = brace_depth.saturating_sub(1),
            TokenKind::Comment(text) => {
                if text.contains("@deprecated")
                    || text.to_ascii_lowercase().contains("todo(compat)")
                {
                    out.facts.push(SourceFact {
                        kind: FactKind::Deprecation,
                        path: rel_path.to_owned(),
                        line: tok.line,
                        detail: String::from("@deprecated"),
                    });
                }
            }
            TokenKind::At => {
                if let Some(Token {
                    kind: TokenKind::Ident(attr),
                    line,
                }) = tokens.get(i + 1)
                {
                    match attr.as_str() {
                        "allow" | "expect" => out.facts.push(SourceFact {
                            kind: FactKind::LintSuppression,
                            path: rel_path.to_owned(),
                            line: *line,
                            detail: format!("@{attr}"),
                        }),
                        "deprecated" => out.facts.push(SourceFact {
                            kind: FactKind::Deprecation,
                            path: rel_path.to_owned(),
                            line: *line,
                            detail: String::from("@deprecated"),
                        }),
                        "test" => out.facts.push(SourceFact {
                            kind: FactKind::InlineTest,
                            path: rel_path.to_owned(),
                            line: *line,
                            detail: String::from("@test"),
                        }),
                        _ => {}
                    }
                }
            }
            TokenKind::Ident(ident) => {
                if is_entry
                    && brace_depth == 0
                    && ident == "pub"
                    && let Some(Token {
                        kind: TokenKind::Ident(next),
                        ..
                    }) = tokens.get(i + 1)
                    && matches!(
                        next.as_str(),
                        "fn" | "struct"
                            | "enum"
                            | "type"
                            | "trait"
                            | "const"
                            | "service"
                            | "layer"
                            | "use"
                    )
                {
                    out.export_count += 1;
                }

                match ident.as_str() {
                    "unsafe" | "ffi" => out.facts.push(SourceFact {
                        kind: FactKind::UnsafeEscape,
                        path: rel_path.to_owned(),
                        line: tok.line,
                        detail: ident.clone(),
                    }),
                    "async" | "await" | "spawn" => out.facts.push(SourceFact {
                        kind: FactKind::AsyncConstruct,
                        path: rel_path.to_owned(),
                        line: tok.line,
                        detail: ident.clone(),
                    }),
                    _ => {}
                }

                // Detect dotted paths like `std.sys.Fs` or `std.sys.Stdio.println`
                if ident == "std"
                    && tokens.get(i + 1).is_some_and(|t| t.kind == TokenKind::Dot)
                {
                    let mut path_parts = vec![ident.as_str()];
                    let mut j = i + 1;
                    while j + 1 < tokens.len() && tokens[j].kind == TokenKind::Dot {
                        if let TokenKind::Ident(ref seg) = tokens[j + 1].kind {
                            path_parts.push(seg.as_str());
                            j += 2;
                        } else {
                            break;
                        }
                    }
                    let full = path_parts.join(".");
                    if path_parts.get(1) == Some(&"sys") {
                        if path_parts.get(2) == Some(&"Stdio") {
                            out.facts.push(SourceFact {
                                kind: FactKind::ConsoleOutput,
                                path: rel_path.to_owned(),
                                line: tok.line,
                                detail: full.clone(),
                            });
                        } else {
                            out.facts.push(SourceFact {
                                kind: FactKind::HostImport,
                                path: rel_path.to_owned(),
                                line: tok.line,
                                detail: full.clone(),
                            });
                        }
                        out.facts.push(SourceFact {
                            kind: FactKind::AmbientRef,
                            path: rel_path.to_owned(),
                            line: tok.line,
                            detail: full,
                        });
                    }
                    i = j;
                    continue;
                }
            }
            TokenKind::Dot
            | TokenKind::LBracket
            | TokenKind::RBracket
            | TokenKind::Colon
            | TokenKind::Comma
            | TokenKind::StringLit(_)
            | TokenKind::Other(_) => {}
        }
        i += 1;
    }
    out
}
