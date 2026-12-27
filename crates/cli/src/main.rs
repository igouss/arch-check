use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use arch_check_core::rules::{LintGroup, lint_info};
use arch_check_core::{Lint, LintLevel, check_repo, lint_catalog};

fn print_usage() {
    println!(
        "arch-check — polyglot Clippy-style architectural lint checker\n\n\
         USAGE:\n\
         \x20 arch-check [check] [ROOT] [--format text|json] [-D|--deny LINT] [-W|--warn LINT] [-A|--allow LINT]\n\
         \x20 arch-check list [--lang rust|typescript|all] [--group GROUP]\n\
         \x20 arch-check explain <LINT|GROUP|all>\n\n\
         LINT LEVELS:\n\
         \x20 -D, --deny <LINT|GROUP|all|warnings>    Treat matching lints (or warnings) as errors\n\
         \x20 -W, --warn <LINT|GROUP|all>             Emit warnings without failing the exit code\n\
         \x20 -A, --allow <LINT|GROUP|all|warnings>   Silence matching lints (or warnings)\n\
         \x20 Targets accept bare names (`forbidden_workspace_dep`) or prefixed (`arch::forbidden_workspace_dep`).\n"
    );
}

fn run_list(lang_filter: Option<&str>, group_filter: Option<&str>) -> ExitCode {
    let lang = lang_filter.unwrap_or("all");
    let group = match group_filter {
        Some(raw) => match LintGroup::parse(raw) {
            Some(g) => Some(g),
            None => {
                eprintln!("unknown group `{raw}` (expected structure|dependencies)");
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };

    if lang == "all" {
        println!("LINT\tGROUP\tDEFAULT\tRUST\tTYPESCRIPT\tDESCRIPTION");
        for info in lint_catalog() {
            if group.is_some_and(|g| info.group != g) {
                continue;
            }
            println!(
                "arch::{}\t{}\t{}\t{}\t{}\t{}",
                info.lint,
                info.group,
                info.default_level,
                info.rust.as_str(),
                info.typescript.as_str(),
                info.summary
            );
        }
        return ExitCode::SUCCESS;
    }

    println!("LINT\tGROUP\tDEFAULT\tENFORCEMENT\tDESCRIPTION");
    for info in lint_catalog() {
        if group.is_some_and(|g| info.group != g) {
            continue;
        }
        let mode = match lang {
            "rust" | "rs" => info.rust,
            "typescript" | "ts" => info.typescript,
            other => {
                eprintln!("unknown language filter: {other} (expected rust|typescript|all)");
                return ExitCode::FAILURE;
            }
        };
        println!(
            "arch::{}\t{}\t{}\t{}\t{}",
            info.lint,
            info.group,
            info.default_level,
            mode.as_str(),
            info.summary
        );
    }
    ExitCode::SUCCESS
}

fn run_explain(target: &str) -> ExitCode {
    let norm = target.trim().strip_prefix("arch::").unwrap_or(target.trim());
    if norm == "all" {
        for info in lint_catalog() {
            println!("arch::{} ({}) — {}", info.lint, info.group, info.summary);
        }
        return ExitCode::SUCCESS;
    }
    if let Some(group) = LintGroup::parse(norm) {
        println!("Group: arch::{group}\n");
        for info in lint_catalog() {
            if info.group == group {
                println!("  arch::{:<28} {}", info.lint, info.summary);
            }
        }
        return ExitCode::SUCCESS;
    }
    if let Some(lint) = Lint::parse(norm) {
        let info = lint_info(lint);
        println!("Lint:        arch::{}", info.lint);
        println!("Group:       arch::{}", info.group);
        println!("Default:     {}", info.default_level);
        println!(
            "Enforcement: rust={} | typescript={}",
            info.rust.as_str(),
            info.typescript.as_str()
        );
        println!("\nWhat it does:\n  {}", info.summary);
        println!("\nWhy it matters:\n  {}", info.why);
        println!("\nHow to fix:\n  {}", info.how_to_fix);
        println!(
            "\nConfiguration:\n  CLI:  arch-check check . -W arch::{0}   # or -A / -D\n  TOML: [lints]\n        {0} = \"warn\"   # deny | warn | allow",
            info.lint
        );
        return ExitCode::SUCCESS;
    }
    eprintln!("unknown lint or group `{target}` (run `arch-check list` to see available lints)");
    ExitCode::FAILURE
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Text,
    Json,
}

struct CheckOptions {
    root: PathBuf,
    format: OutputFormat,
    overrides: Vec<(LintLevel, String)>,
}

fn parse_check_args(args: &[String]) -> Result<CheckOptions, String> {
    let mut opts = CheckOptions {
        root: PathBuf::from("."),
        format: OutputFormat::Text,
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
                    "json" => opts.format = OutputFormat::Json,
                    "text" => opts.format = OutputFormat::Text,
                    other => return Err(format!("unknown format `{other}` (expected text|json)")),
                }
                i += 2;
            }
            "--json" => {
                opts.format = OutputFormat::Json;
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

fn run_check(opts: &CheckOptions) -> ExitCode {
    let mut snapshot = arch_check::scan_repo(&opts.root);
    for (level, target) in &opts.overrides {
        if let Err(err) = snapshot.lint_config.apply(target, *level) {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    }

    let findings = check_repo(&snapshot);
    let errors = findings.iter().filter(|f| f.level == LintLevel::Deny).count();
    let warnings = findings.iter().filter(|f| f.level == LintLevel::Warn).count();
    let ok = errors == 0;

    match opts.format {
        OutputFormat::Json => {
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
            if let Ok(rendered) = serde_json::to_string_pretty(&payload) {
                println!("{rendered}");
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        OutputFormat::Text => {
            for finding in &findings {
                eprintln!("{finding}");
            }

            if ok {
                if warnings > 0 {
                    println!(
                        "arch-check ok ({} units verified, {warnings} warning(s))",
                        snapshot.units.len()
                    );
                } else {
                    println!("arch-check ok ({} units verified)", snapshot.units.len());
                }
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(first) = args.first().map(String::as_str) else {
        let opts = CheckOptions {
            root: PathBuf::from("."),
            format: OutputFormat::Text,
            overrides: Vec::new(),
        };
        return run_check(&opts);
    };

    match first {
        "-h" | "--help" | "help" => {
            print_usage();
            ExitCode::SUCCESS
        }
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
            None => {
                eprintln!("usage: arch-check explain <LINT|GROUP|all>");
                ExitCode::FAILURE
            }
        },
        "check" => match parse_check_args(&args[1..]) {
            Ok(opts) => run_check(&opts),
            Err(err) => {
                eprintln!("error: {err}");
                print_usage();
                ExitCode::FAILURE
            }
        },
        _ => match parse_check_args(&args) {
            Ok(opts) => run_check(&opts),
            Err(err) => {
                eprintln!("error: {err}");
                print_usage();
                ExitCode::FAILURE
            }
        },
    }
}
