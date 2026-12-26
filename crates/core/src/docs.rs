use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ir::{MarkdownDoc, RepoSnapshot};
use crate::rules::{Finding, RuleId};

pub fn check_docs(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    check_adrs(repo, findings);
    check_spec_ids(repo, findings);
    check_markdown_links_and_tombstones(repo, findings);
    check_doc_abstraction_level(repo, findings);
}

fn strip_fenced_blocks(markdown: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for (idx, line) in markdown.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence {
            out.push((idx.saturating_add(1), line));
        }
    }
    out
}

fn strip_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for ch in line.chars() {
        if ch == '`' {
            in_code = !in_code;
            continue;
        }
        if !in_code {
            out.push(ch);
        }
    }
    out
}

fn extract_level2_sections<'a>(lines: &[(usize, &'a str)]) -> BTreeMap<String, Vec<&'a str>> {
    let mut sections: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut body: Vec<&str> = Vec::new();
    for &(_, line) in lines {
        if let Some(heading) = line.strip_prefix("## ") {
            if let Some(prev) = current.take() {
                sections.insert(prev, body);
                body = Vec::new();
            }
            current = Some(String::from(heading.trim()));
        } else if current.is_some() {
            body.push(line);
        }
    }
    if let Some(prev) = current {
        sections.insert(prev, body);
    }
    sections
}

fn is_markdown_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.starts_with('|') {
        return false;
    }
    let mut saw_cell = false;
    for cell in trimmed.split('|') {
        let cell = cell.trim();
        if cell.is_empty() {
            continue;
        }
        let stripped = cell.trim_start_matches(':').trim_end_matches(':');
        if stripped.len() < 3 || !stripped.chars().all(|c| c == '-') {
            return false;
        }
        saw_cell = true;
    }
    saw_cell
}

fn parse_adr_status(lines: &[(usize, &str)]) -> Option<&'static str> {
    for &(_, line) in lines {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("- **Status:**") {
            let value = rest.trim();
            if value.starts_with("Accepted") {
                return Some("Accepted");
            }
            if value.starts_with("Proposed") {
                return Some("Proposed");
            }
        }
    }
    None
}

fn is_iso_date(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    if bytes.len() < 10 {
        return false;
    }
    let prefix = bytes.get(..10).unwrap_or(&[]);
    let is_digit = |i: usize| prefix.get(i).is_some_and(u8::is_ascii_digit);
    is_digit(0)
        && is_digit(1)
        && is_digit(2)
        && is_digit(3)
        && prefix.get(4) == Some(&b'-')
        && is_digit(5)
        && is_digit(6)
        && prefix.get(7) == Some(&b'-')
        && is_digit(8)
        && is_digit(9)
}

fn has_valid_adr_date(lines: &[(usize, &str)]) -> bool {
    lines.iter().any(|&(_, line)| {
        line.trim()
            .strip_prefix("- **Date:**")
            .is_some_and(|rest| is_iso_date(rest.trim()))
    })
}

fn contains_verify_marker(lines: &[(usize, &str)]) -> bool {
    lines.iter().any(|&(_, line)| {
        let lower = line.to_ascii_lowercase();
        lower.contains("[verify ") || lower.contains("[verify]")
    })
}

fn check_adrs(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    let mut adr_paths: BTreeSet<&str> = BTreeSet::new();

    for doc in &repo.docs {
        if !doc.is_adr {
            continue;
        }
        adr_paths.insert(doc.path.as_str());
        let lines = strip_fenced_blocks(&doc.content);
        let status = parse_adr_status(&lines);
        if status.is_none() {
            findings.push(Finding {
                rule: RuleId::F7_6,
                path: doc.path.clone(),
                line: None,
                message: String::from(
                    "Set `- **Status:** Accepted` or `Proposed` (delete obsolete ADRs instead of Superseded/Deprecated; git holds history).",
                ),
            });
        }
        if !has_valid_adr_date(&lines) {
            findings.push(Finding {
                rule: RuleId::F7_6,
                path: doc.path.clone(),
                line: None,
                message: String::from(
                    "Add `- **Date:** YYYY-MM-DD` to the ADR metadata header.",
                ),
            });
        }
        let sections = extract_level2_sections(&lines);
        if !sections.contains_key("Decision") {
            findings.push(Finding {
                rule: RuleId::F7_6,
                path: doc.path.clone(),
                line: None,
                message: String::from("Add a `## Decision` section to the ADR."),
            });
        }
        if !sections.contains_key("Revisit When") {
            findings.push(Finding {
                rule: RuleId::F7_6,
                path: doc.path.clone(),
                line: None,
                message: String::from(
                    "Add a `## Revisit When` section naming falsification triggers.",
                ),
            });
        }
        let has_tradeoffs_table = sections
            .get("Trade-offs")
            .is_some_and(|body| body.iter().any(|line| is_markdown_table_separator(line)));
        if !has_tradeoffs_table {
            findings.push(Finding {
                rule: RuleId::F7_6,
                path: doc.path.clone(),
                line: None,
                message: String::from(
                    "Add a `## Trade-offs` section with a Markdown comparison table.",
                ),
            });
        }
        if status == Some("Accepted") && contains_verify_marker(&lines) {
            findings.push(Finding {
                rule: RuleId::F7_6,
                path: doc.path.clone(),
                line: None,
                message: String::from(
                    "Keep ADR `Status: Proposed` until all `[verify ...]` items are resolved.",
                ),
            });
        }
    }

    if adr_paths.is_empty() {
        return;
    }

    for doc in &repo.docs {
        if !doc.is_architecture_md && !doc.is_spec_readme {
            continue;
        }
        let linked = extract_linked_adr_paths(doc);
        if linked.is_empty() {
            continue;
        }
        for adr in &adr_paths {
            if !linked.contains(*adr) {
                findings.push(Finding {
                    rule: RuleId::F7_6,
                    path: doc.path.clone(),
                    line: None,
                    message: format!("Index \"{adr}\" in {} (or delete it if obsolete).", doc.path),
                });
            }
        }
    }
}

fn extract_linked_adr_paths(doc: &MarkdownDoc) -> BTreeSet<String> {
    let mut linked = BTreeSet::new();
    let parent = parent_dir(&doc.path);
    for (_, line) in strip_fenced_blocks(&doc.content) {
        let clean = strip_inline_code(line);
        for target in extract_markdown_links(&clean) {
            let path_part = target.split('#').next().unwrap_or("");
            if path_part.is_empty() || is_external_or_anchor(target) {
                continue;
            }
            if let Some(resolved) = normalize_rel_path(parent, path_part)
                && resolved.starts_with("docs/adr/D")
                && resolved.ends_with(".md")
            {
                linked.insert(resolved);
            }
        }
    }
    linked
}

fn parse_bullet_code_token(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("- **`")?;
    let end = rest.find("`**")?;
    rest.get(..end)
}

fn is_spec_id_token(token: &str) -> bool {
    if let Some(rest) = token.strip_prefix('P') {
        return !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    }
    let Some((prefix, num)) = token.rsplit_once('-') else {
        return false;
    };
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if let Some(area) = prefix.strip_prefix("INV-") {
        return !area.is_empty()
            && area
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b == b'-');
    }
    prefix.len() >= 2 && prefix.bytes().all(|b| b.is_ascii_uppercase())
}

fn extract_spec_ids(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for raw in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        if is_spec_id_token(raw) {
            out.push(raw);
        }
    }
    out
}

fn check_spec_ids(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    for doc in &repo.docs {
        if !doc.is_spec_readme {
            continue;
        }
        let mut defined: BTreeSet<&str> = BTreeSet::new();
        let mut referenced: BTreeSet<&str> = BTreeSet::new();

        for (line_no, line) in strip_fenced_blocks(&doc.content) {
            if let Some(tok) = parse_bullet_code_token(line)
                && is_spec_id_token(tok)
                && !tok.starts_with('P')
            {
                if !defined.insert(tok) {
                    findings.push(Finding {
                        rule: RuleId::F7_8,
                        path: doc.path.clone(),
                        line: Some(line_no),
                        message: format!("Remove duplicate spec ID \"{tok}\"."),
                    });
                }
                continue;
            }
            if let Some(tok) = parse_bullet_code_token(line.trim_start())
                && tok.starts_with('P')
                && is_spec_id_token(tok)
            {
                if !defined.insert(tok) {
                    findings.push(Finding {
                        rule: RuleId::F7_8,
                        path: doc.path.clone(),
                        line: Some(line_no),
                        message: format!("Remove duplicate property ID \"{tok}\"."),
                    });
                }
                if let Some(idx) = line.find("covers ") {
                    let tail = line.get(idx..).unwrap_or("");
                    let scope = match tail.find(')') {
                        Some(end) => tail.get(..end).unwrap_or(tail),
                        None => tail,
                    };
                    for id in extract_spec_ids(scope) {
                        referenced.insert(id);
                    }
                }
                continue;
            }
            if line.starts_with('|') {
                let cols: Vec<&str> = line.split('|').map(str::trim).collect();
                let slice_col = cols.get(1).copied().unwrap_or("");
                if slice_col.starts_with("**`S") && slice_col.ends_with("`**") {
                    for col in cols.iter().skip(2) {
                        for id in extract_spec_ids(col) {
                            referenced.insert(id);
                        }
                    }
                }
            }
        }

        if !defined.is_empty() {
            for id in referenced {
                if !defined.contains(id) {
                    findings.push(Finding {
                        rule: RuleId::F7_8,
                        path: doc.path.clone(),
                        line: None,
                        message: format!(
                            "Define \"{id}\" in {} or remove the stale reference.",
                            doc.path
                        ),
                    });
                }
            }
            for cover in &repo.test_covers {
                if !defined.contains(cover.id.as_str()) {
                    findings.push(Finding {
                        rule: RuleId::F7_5,
                        path: cover.path.clone(),
                        line: Some(cover.line),
                        message: format!(
                            "Test `covers: {}` does not match any spec ID defined in {}.",
                            cover.id, doc.path
                        ),
                    });
                }
            }
        }
    }
}

fn is_external_or_anchor(target: &str) -> bool {
    target.starts_with('#')
        || target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("mailto:")
        || target.starts_with("file://")
}

fn extract_markdown_links(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let cur = bytes.get(i).copied();
        let next = bytes.get(i.saturating_add(1)).copied();
        if cur == Some(b']') && next == Some(b'(') {
            let start = i.saturating_add(2);
            if let Some(rest) = line.get(start..)
                && let Some(rel_end) = rest.find(')')
            {
                let raw = rest.get(..rel_end).unwrap_or("").trim();
                let target = raw.split_whitespace().next().unwrap_or("");
                if !target.is_empty() {
                    out.push(target);
                }
                i = start.saturating_add(rel_end).saturating_add(1);
                continue;
            }
        }
        i = i.saturating_add(1);
    }
    out
}

fn parent_dir(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir,
        None => "",
    }
}

fn normalize_rel_path(base_dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if !base_dir.is_empty() {
        for seg in base_dir.split('/') {
            if !seg.is_empty() && seg != "." {
                parts.push(seg);
            }
        }
    }
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop()?;
        } else {
            parts.push(seg);
        }
    }
    Some(parts.join("/"))
}

fn contains_doc_tombstone(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.contains("@deprecated") {
        return true;
    }
    if let Some(idx) = lower.find("todo(") {
        let after = lower.get(idx.saturating_add(5)..).unwrap_or("").trim_start();
        if let Some(after_compat) = after.strip_prefix("compat")
            && after_compat.trim_start().starts_with(')')
        {
            return true;
        }
    }
    false
}

fn check_markdown_links_and_tombstones(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    for doc in &repo.docs {
        let base_dir = parent_dir(&doc.path);
        for (line_no, line) in strip_fenced_blocks(&doc.content) {
            let clean = strip_inline_code(line);
            if contains_doc_tombstone(&clean) {
                findings.push(Finding {
                    rule: RuleId::F3_2,
                    path: doc.path.clone(),
                    line: Some(line_no),
                    message: String::from(
                        "Refactor and delete obsolete references instead of leaving `@deprecated` or `TODO(compat)` tombstones.",
                    ),
                });
            }
            for target in extract_markdown_links(&clean) {
                if is_external_or_anchor(target) {
                    continue;
                }
                let path_part = target.split('#').next().unwrap_or("");
                if path_part.is_empty() {
                    continue;
                }
                let exists = normalize_rel_path(base_dir, path_part)
                    .is_some_and(|norm| repo.existing_paths.contains(&norm));
                if !exists {
                    findings.push(Finding {
                        rule: RuleId::F7_7,
                        path: doc.path.clone(),
                        line: Some(line_no),
                        message: format!(
                            "Update or remove broken relative link `{target}` so docs never point at deleted files."
                        ),
                    });
                }
            }
        }
    }
}

fn is_changelog(path: &str) -> bool {
    path == "CHANGELOG.md" || path.ends_with("/CHANGELOG.md")
}

fn is_token_delimiter(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '`' | '*' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '"' | '\'' | '|' | '<' | '>'
        )
}

fn strip_urls(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for word in line.split_whitespace() {
        let trimmed = word.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '`'));
        if trimmed.starts_with("https://")
            || trimmed.starts_with("http://")
            || trimmed.starts_with("file://")
            || trimmed.contains("](https://")
            || trimmed.contains("](http://")
        {
            if let Some((label, _)) = word.split_once("](") {
                out.push_str(label);
                out.push(' ');
            }
            continue;
        }
        out.push_str(word);
        out.push(' ');
    }
    out
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_numeric_literal(s: &str) -> bool {
    let s = s.trim_start_matches('~');
    if s.is_empty() {
        return false;
    }
    if let Some((a, b)) = s.split_once('.') {
        return is_ascii_digits(a) && is_ascii_digits(b);
    }
    is_ascii_digits(s)
}

fn is_octal_digits(s: &str) -> bool {
    (s.len() == 3 || s.len() == 4) && s.bytes().all(|b| matches!(b, b'0'..=b'7'))
}

fn is_unix_octal_mode(prev_lower: &str, tok: &str) -> bool {
    if let Some(rest) = tok.strip_prefix("0o") {
        return is_octal_digits(rest);
    }
    matches!(prev_lower, "mode" | "chmod")
        && tok.len() == 4
        && tok.starts_with('0')
        && is_octal_digits(tok)
}

fn is_loopback_or_port(prev_lower: &str, tok: &str) -> bool {
    if tok.contains("127.0.0.1") || tok.contains("0.0.0.0") {
        return true;
    }
    if let Some(rest) = tok.strip_prefix("localhost:") {
        let port = rest.split('/').next().unwrap_or("");
        return (2..=5).contains(&port.len()) && is_ascii_digits(port);
    }
    prev_lower == "port" && (2..=5).contains(&tok.len()) && is_ascii_digits(tok)
}

fn is_code_budget(prev: &str, tok: &str) -> bool {
    let lower = tok.to_ascii_lowercase();
    if lower == "loc" && prev.bytes().any(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some(stem) = lower
        .strip_suffix("-loc")
        .or_else(|| lower.strip_suffix("-line"))
        .or_else(|| lower.strip_suffix("-lines"))
    {
        return stem.bytes().any(|b| b.is_ascii_digit());
    }
    false
}

fn is_percentage(tok: &str) -> bool {
    tok.strip_suffix('%').is_some_and(is_numeric_literal)
}

fn is_compact_duration(tok: &str) -> bool {
    for suffix in ["ms", "secs", "sec", "mins", "min", "hrs", "hr", "s", "h", "d"] {
        if let Some(num) = tok.strip_suffix(suffix)
            && is_numeric_literal(num)
        {
            return true;
        }
    }
    false
}

fn is_duration_pair(prev: &str, tok_lower: &str) -> bool {
    is_numeric_literal(prev)
        && matches!(
            tok_lower,
            "ms" | "second"
                | "seconds"
                | "sec"
                | "secs"
                | "minute"
                | "minutes"
                | "min"
                | "mins"
                | "hour"
                | "hours"
                | "hr"
                | "hrs"
                | "day"
                | "days"
        )
}

fn is_pinned_version(prev_lower: &str, tok: &str) -> bool {
    let stripped = tok
        .trim_start_matches(['v', 'V'])
        .trim_end_matches(['+', '.', ':']);
    let mut parts = stripped.split('.');
    if let (Some(maj), Some(min), Some(pat), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    {
        let pat_num = pat.split(['-', '+']).next().unwrap_or("");
        if is_ascii_digits(maj) && is_ascii_digits(min) && is_ascii_digits(pat_num) {
            return true;
        }
    }
    if let Some((maj, rest)) = stripped.split_once('.')
        && is_ascii_digits(maj)
        && (rest == "x" || rest == "X")
    {
        return true;
    }
    if matches!(prev_lower, ">=" | "<=" | "==" | ">" | "<") {
        let mut p2 = stripped.split('.');
        if let (Some(maj), Some(min)) = (p2.next(), p2.next())
            && is_ascii_digits(maj)
            && is_ascii_digits(min)
        {
            return true;
        }
    }
    if matches!(
        prev_lower,
        "node" | "node.js" | "rust" | "python" | "go" | "blood" | "effect" | "cucumber"
    ) {
        if let Some(base) = tok.strip_suffix('+')
            && is_numeric_literal(base)
        {
            return true;
        }
        let mut p2 = stripped.split('.');
        if let (Some(maj), Some(min), None) = (p2.next(), p2.next(), p2.next())
            && is_ascii_digits(maj)
            && is_ascii_digits(min)
        {
            return true;
        }
    }
    false
}

fn is_http_status_code(tok: &str) -> bool {
    matches!(
        tok,
        "200" | "201" | "204" | "301" | "302" | "304" | "307" | "308" | "400" | "401" | "403"
            | "404" | "409" | "413" | "422" | "429" | "500" | "502" | "503" | "504"
    )
}

fn line_has_http_context(lower: &str) -> bool {
    lower.contains("http")
        || lower.contains("status")
        || lower.contains("returns ")
        || lower.contains("reject")
        || lower.contains("endpoint")
        || lower.contains("origin")
        || lower.contains("oauth")
        || lower.contains("unauthorized")
        || lower.contains("forbidden")
        || lower.contains("conflict")
        || lower.contains("get /")
        || lower.contains("post /")
        || lower.contains("put /")
        || lower.contains("delete /")
}

fn check_doc_abstraction_level(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    if repo.existing_paths.contains("foundations/sim-seeds.txt") {
        findings.push(Finding {
            rule: RuleId::F7_9,
            path: String::from("foundations/sim-seeds.txt"),
            line: None,
            message: String::from(
                "Remove static simulation seed list from docs/foundations; keep deterministic seeds inside test harnesses.",
            ),
        });
    }

    for doc in &repo.docs {
        if is_changelog(&doc.path) {
            continue;
        }
        for (line_no, raw_line) in strip_fenced_blocks(&doc.content) {
            let trimmed = raw_line.trim();
            if trimmed.starts_with("- **Date:**") {
                continue;
            }

            // Detect loopback/explicit ports before stripping URLs (e.g. `http://127.0.0.1:8787`).
            let raw_tokens: Vec<&str> = raw_line
                .split(is_token_delimiter)
                .filter(|t| !t.is_empty())
                .collect();
            let mut flagged_line = false;
            let mut prev = "";
            for tok in &raw_tokens {
                let clean = tok.trim_end_matches(['.', ':']);
                let prev_lower = prev.to_ascii_lowercase();
                if is_loopback_or_port(&prev_lower, clean) {
                    findings.push(Finding {
                        rule: RuleId::F7_9,
                        path: doc.path.clone(),
                        line: Some(line_no),
                        message: format!(
                            "Remove loopback/port detail `{clean}` from docs; keep bind addresses and ports in code/config."
                        ),
                    });
                    flagged_line = true;
                    break;
                }
                prev = clean;
            }
            if flagged_line {
                continue;
            }

            let scrubbed = strip_urls(raw_line);
            let lower_line = scrubbed.to_ascii_lowercase();
            let http_ctx = line_has_http_context(&lower_line);
            let tokens: Vec<&str> = scrubbed
                .split(is_token_delimiter)
                .filter(|t| !t.is_empty())
                .collect();

            let mut prev = "";
            for tok in &tokens {
                let clean = tok.trim_end_matches(['.', ':']);
                if clean.is_empty() {
                    continue;
                }
                let clean_lower = clean.to_ascii_lowercase();
                let prev_lower = prev.to_ascii_lowercase();

                let reason = if is_unix_octal_mode(&prev_lower, clean) {
                    Some("Unix file permission mode")
                } else if is_code_budget(prev, clean) {
                    Some("LOC/line-count budget")
                } else if is_percentage(clean) {
                    Some("percentage/metric literal")
                } else if is_compact_duration(clean) || is_duration_pair(prev, &clean_lower) {
                    Some("duration/TTL/schedule literal")
                } else if is_pinned_version(&prev_lower, clean) {
                    Some("pinned software/dependency version")
                } else if is_http_status_code(clean) && (prev_lower == "http" || http_ctx) {
                    Some("HTTP status code")
                } else {
                    None
                };

                if let Some(kind) = reason {
                    findings.push(Finding {
                        rule: RuleId::F7_9,
                        path: doc.path.clone(),
                        line: Some(line_no),
                        message: format!(
                            "Remove {kind} (`{clean}`) from docs; keep implementation details in code or mechanical checks."
                        ),
                    });
                    break;
                }
                prev = clean;
            }
        }
    }
}
