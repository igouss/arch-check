mod extract;
mod scan;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use arch_check_core::ir::RepoSnapshot;
use arch_check_core::rules::{LintGroup, lint_info};
use arch_check_core::{Lint, LintLevel, check_repo, lint_catalog};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutput {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

impl CliOutput {
    fn ok(stdout: String, stderr: String) -> Self {
        Self {
            ok: true,
            stdout,
            stderr,
        }
    }

    fn err(stdout: String, stderr: String) -> Self {
        Self {
            ok: false,
            stdout,
            stderr,
        }
    }
}

#[must_use]
pub fn scan_repo(root: &Path) -> RepoSnapshot {
    scan::scan_repo(root)
}

fn usage_text() -> String {
    String::from(
        "arch-check — polyglot Clippy-style architectural lint checker\n\n\
         USAGE:\n\
         \x20 arch-check [check] [ROOT] [--format text|json] [-D|--deny LINT] [-W|--warn LINT] [-A|--allow LINT]\n\
         \x20 arch-check list [--lang rust|typescript|all] [--group GROUP]\n\
         \x20 arch-check explain <LINT|GROUP|all>\n\n\
         LINT LEVELS:\n\
         \x20 -D, --deny <LINT|GROUP|all|warnings>    Treat matching lints (or warnings) as errors\n\
         \x20 -W, --warn <LINT|GROUP|all>             Emit warnings without failing the exit code\n\
         \x20 -A, --allow <LINT|GROUP|all|warnings>   Silence matching lints (or warnings)\n\
         \x20 Targets accept bare names (`impure_core`) or prefixed (`arch::impure_core`).\n",
    )
}

fn run_list(lang_filter: Option<&str>, group_filter: Option<&str>) -> CliOutput {
    let lang = lang_filter.unwrap_or("all");
    let group = match group_filter {
        Some(raw) => match LintGroup::parse(raw) {
            Some(g) => Some(g),
            None => {
                return CliOutput::err(
                    String::new(),
                    format!(
                        "unknown group `{raw}` (expected purity|safety|structure|hygiene|dependencies)\n"
                    ),
                );
            }
        },
        None => None,
    };

    let mut stdout = String::new();
    if lang == "all" {
        let _ = writeln!(stdout, "LINT\tGROUP\tDEFAULT\tRUST\tTYPESCRIPT\tDESCRIPTION");
        for info in lint_catalog() {
            if group.is_some_and(|g| info.group != g) {
                continue;
            }
            let _ = writeln!(
                stdout,
                "arch::{}\t{}\t{}\t{}\t{}\t{}",
                info.lint,
                info.group,
                info.default_level,
                info.rust.as_str(),
                info.typescript.as_str(),
                info.summary
            );
        }
        return CliOutput::ok(stdout, String::new());
    }

    let _ = writeln!(stdout, "LINT\tGROUP\tDEFAULT\tENFORCEMENT\tDESCRIPTION");
    for info in lint_catalog() {
        if group.is_some_and(|g| info.group != g) {
            continue;
        }
        let mode = match lang {
            "rust" | "rs" => info.rust,
            "typescript" | "ts" => info.typescript,
            other => {
                return CliOutput::err(
                    String::new(),
                    format!("unknown language filter: {other} (expected rust|typescript|all)\n"),
                );
            }
        };
        let _ = writeln!(
            stdout,
            "arch::{}\t{}\t{}\t{}\t{}",
            info.lint,
            info.group,
            info.default_level,
            mode.as_str(),
            info.summary
        );
    }
    CliOutput::ok(stdout, String::new())
}

fn run_explain(target: &str) -> CliOutput {
    let norm = target.trim().strip_prefix("arch::").unwrap_or(target.trim());
    let mut stdout = String::new();
    if norm == "all" {
        for info in lint_catalog() {
            let _ = writeln!(
                stdout,
                "arch::{} ({}) — {}",
                info.lint, info.group, info.summary
            );
        }
        return CliOutput::ok(stdout, String::new());
    }
    if let Some(group) = LintGroup::parse(norm) {
        let _ = writeln!(stdout, "Group: arch::{group}\n");
        for info in lint_catalog() {
            if info.group == group {
                let _ = writeln!(stdout, "  arch::{:<28} {}", info.lint, info.summary);
            }
        }
        return CliOutput::ok(stdout, String::new());
    }
    if let Some(lint) = Lint::parse(norm) {
        let info = lint_info(lint);
        let _ = writeln!(stdout, "Lint:        arch::{}", info.lint);
        let _ = writeln!(stdout, "Group:       arch::{}", info.group);
        let _ = writeln!(stdout, "Default:     {}", info.default_level);
        let _ = writeln!(
            stdout,
            "Enforcement: rust={} | typescript={}",
            info.rust.as_str(),
            info.typescript.as_str()
        );
        let _ = writeln!(stdout, "\nWhat it does:\n  {}", info.summary);
        let _ = writeln!(stdout, "\nWhy it matters:\n  {}", info.why);
        let _ = writeln!(stdout, "\nHow to fix:\n  {}", info.how_to_fix);
        let _ = writeln!(
            stdout,
            "\nConfiguration:\n  CLI:  arch-check check . -W arch::{0}   # or -A / -D\n  TOML: [lints]\n        {0} = \"warn\"   # deny | warn | allow",
            info.lint
        );
        return CliOutput::ok(stdout, String::new());
    }
    CliOutput::err(
        String::new(),
        format!("unknown lint or group `{target}` (run `arch-check list` to see available lints)\n"),
    )
}

struct CheckOptions {
    root: PathBuf,
    json: bool,
    overrides: Vec<(LintLevel, String)>,
}

fn parse_check_args(args: &[String]) -> Result<CheckOptions, String> {
    let mut opts = CheckOptions {
        root: PathBuf::from("."),
        json: false,
        overrides: Vec::new(),
    };
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--format" => {
                let val = args
                    .get(i + 1)
                    .map(String::as_str)
                    .ok_or_else(|| String::from("missing value after `--format`"))?;
                match val {
                    "json" => opts.json = true,
                    "text" => opts.json = false,
                    other => return Err(format!("unknown format `{other}` (expected text|json)")),
                }
                i += 2;
            }
            "--json" => {
                opts.json = true;
                i += 1;
            }
            "-D" | "--deny" => {
                let target = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing lint or group after `{arg}`"))?;
                opts.overrides.push((LintLevel::Deny, target.clone()));
                i += 2;
            }
            "-W" | "--warn" => {
                let target = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing lint or group after `{arg}`"))?;
                opts.overrides.push((LintLevel::Warn, target.clone()));
                i += 2;
            }
            "-A" | "--allow" => {
                let target = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing lint or group after `{arg}`"))?;
                opts.overrides.push((LintLevel::Allow, target.clone()));
                i += 2;
            }
            other => {
                if let Some(target) = other.strip_prefix("-D")
                    && !target.is_empty()
                {
                    opts.overrides.push((LintLevel::Deny, target.to_owned()));
                    i += 1;
                } else if let Some(target) = other.strip_prefix("-W")
                    && !target.is_empty()
                {
                    opts.overrides.push((LintLevel::Warn, target.to_owned()));
                    i += 1;
                } else if let Some(target) = other.strip_prefix("-A")
                    && !target.is_empty()
                {
                    opts.overrides.push((LintLevel::Allow, target.to_owned()));
                    i += 1;
                } else if other.starts_with('-') {
                    return Err(format!("unknown flag: {other}"));
                } else {
                    opts.root = PathBuf::from(other);
                    i += 1;
                }
            }
        }
    }
    Ok(opts)
}

fn run_check(opts: &CheckOptions) -> CliOutput {
    let mut snapshot = scan::scan_repo(&opts.root);
    for (level, target) in &opts.overrides {
        if let Err(err) = snapshot.lint_config.apply(target, *level) {
            return CliOutput::err(String::new(), format!("error: {err}\n"));
        }
    }

    let findings = check_repo(&snapshot);
    let errors = findings.iter().filter(|f| f.level == LintLevel::Deny).count();
    let warnings = findings.iter().filter(|f| f.level == LintLevel::Warn).count();
    let ok = errors == 0;

    if opts.json {
        let json_findings: Vec<serde_json::Value> = findings
            .iter()
            .map(|f| {
                serde_json::json!({
                    "lint": f.lint.as_str(),
                    "group": f.lint.group().as_str(),
                    "level": f.level.as_str(),
                    "path": f.path,
                    "line": f.line,
                    "message": f.message,
                })
            })
            .collect();
        let payload = serde_json::json!({
            "ok": ok,
            "units": snapshot.units.len(),
            "errors": errors,
            "warnings": warnings,
            "findings": json_findings,
        });
        let mut stdout = String::new();
        if let Ok(rendered) = serde_json::to_string_pretty(&payload) {
            let _ = writeln!(stdout, "{rendered}");
        }
        return CliOutput {
            ok,
            stdout,
            stderr: String::new(),
        };
    }

    let mut stderr = String::new();
    for finding in &findings {
        let _ = writeln!(stderr, "{finding}");
    }

    if ok {
        let stdout = if warnings > 0 {
            format!(
                "arch-check ok ({} units verified, {warnings} warning(s))\n",
                snapshot.units.len()
            )
        } else {
            format!("arch-check ok ({} units verified)\n", snapshot.units.len())
        };
        CliOutput::ok(stdout, stderr)
    } else {
        CliOutput::err(String::new(), stderr)
    }
}

#[must_use]
pub fn run_args<I, S>(args: I) -> CliOutput
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args.into_iter().map(|s| s.as_ref().to_owned()).collect();
    let Some(first) = args.first().map(String::as_str) else {
        let opts = CheckOptions {
            root: PathBuf::from("."),
            json: false,
            overrides: Vec::new(),
        };
        return run_check(&opts);
    };

    match first {
        "-h" | "--help" | "help" => CliOutput::ok(usage_text(), String::new()),
        "list" | "--list" => {
            let mut lang = None;
            let mut group = None;
            let mut i = 1usize;
            while i < args.len() {
                if args[i] == "--lang" {
                    lang = args.get(i + 1).map(String::as_str);
                    i += 2;
                } else if args[i] == "--group" {
                    group = args.get(i + 1).map(String::as_str);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            run_list(lang, group)
        }
        "explain" => match args.get(1).map(String::as_str) {
            Some(target) => run_explain(target),
            None => CliOutput::err(
                String::new(),
                String::from("usage: arch-check explain <LINT|GROUP|all>\n"),
            ),
        },
        "check" => match parse_check_args(&args[1..]) {
            Ok(opts) => run_check(&opts),
            Err(err) => CliOutput::err(usage_text(), format!("error: {err}\n")),
        },
        _ => match parse_check_args(&args) {
            Ok(opts) => run_check(&opts),
            Err(err) => CliOutput::err(usage_text(), format!("error: {err}\n")),
        },
    }
}
