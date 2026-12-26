mod ambient_sync;
mod extract;
mod scan;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arch_check_core::{check_repo, rule_catalog};

fn print_usage() {
    println!(
        "arch-check — polyglot architectural fitness-function checker\n\n\
         USAGE:\n\
         \x20 arch-check [check] [ROOT] [--format text|json]\n\
         \x20 arch-check list [--lang rust|typescript|blood|generic|all]\n\
         \x20 arch-check ambient [ROOT]\n\
         \x20 arch-check fixtures [DIR]\n"
    );
}

fn run_list(lang_filter: Option<&str>) -> ExitCode {
    let lang = lang_filter.unwrap_or("all");
    if lang == "all" {
        println!("RULE\tRUST\tTYPESCRIPT\tBLOOD\tGENERIC\tDESCRIPTION");
        for rule in rule_catalog() {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                rule.id,
                rule.rust.as_str(),
                rule.typescript.as_str(),
                rule.blood.as_str(),
                rule.generic.as_str(),
                rule.summary
            );
        }
        return ExitCode::SUCCESS;
    }

    println!("RULE\tENFORCEMENT\tDESCRIPTION");
    for rule in rule_catalog() {
        let mode = match lang {
            "rust" | "rs" => rule.rust,
            "typescript" | "ts" => rule.typescript,
            "blood" => rule.blood,
            "generic" => rule.generic,
            other => {
                eprintln!("unknown language filter: {other} (expected rust|typescript|blood|generic|all)");
                return ExitCode::FAILURE;
            }
        };
        println!("{}\t{}\t{}", rule.id, mode.as_str(), rule.summary);
    }
    ExitCode::SUCCESS
}

fn run_check(root: &Path, json: bool) -> ExitCode {
    let snapshot = scan::scan_repo(root);
    let findings = check_repo(&snapshot);

    if json {
        let payload = serde_json::json!({
            "ok": findings.is_empty(),
            "units": snapshot.units.len(),
            "docs": snapshot.docs.len(),
            "findings": findings,
        });
        if let Ok(rendered) = serde_json::to_string_pretty(&payload) {
            println!("{rendered}");
        }
        return if findings.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    if findings.is_empty() {
        println!(
            "arch-check ok ({} units, {} docs verified)",
            snapshot.units.len(),
            snapshot.docs.len()
        );
        ExitCode::SUCCESS
    } else {
        for finding in &findings {
            eprintln!("{finding}");
        }
        ExitCode::FAILURE
    }
}

fn is_rule_dir_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('F') else {
        return false;
    };
    let Some((major, minor)) = rest.split_once('.') else {
        return false;
    };
    !major.is_empty()
        && major.bytes().all(|b| b.is_ascii_digit())
        && !minor.is_empty()
        && minor.bytes().all(|b| b.is_ascii_digit())
}

fn collect_fixture_dirs(dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_rule_dir_name(name) {
            out.push((name.to_owned(), path));
        } else {
            collect_fixture_dirs(&path, out);
        }
    }
}

fn run_fixtures(dir: &Path) -> ExitCode {
    let mut fixtures = Vec::new();
    collect_fixture_dirs(dir, &mut fixtures);
    if fixtures.is_empty() {
        eprintln!(
            "F7.4 {}: No negative fixtures found under directory.",
            dir.display()
        );
        return ExitCode::FAILURE;
    }

    let mut failed = 0usize;
    for (expected_rule, fixture_path) in &fixtures {
        let snapshot = scan::scan_repo(fixture_path);
        let findings = check_repo(&snapshot);
        let matched = findings
            .iter()
            .any(|f| f.rule.as_str() == expected_rule.as_str());
        if !matched {
            failed += 1;
            let got: Vec<String> = findings.iter().map(ToString::to_string).collect();
            eprintln!(
                "F7.4 {}: Expected fixture to fail with rule {expected_rule}, got: [{}]",
                fixture_path.display(),
                got.join("; ")
            );
        }
    }

    if failed > 0 {
        ExitCode::FAILURE
    } else {
        println!("fixtures ok ({} negative fixtures verified)", fixtures.len());
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(first) = args.first().map(String::as_str) else {
        return run_check(Path::new("."), false);
    };

    match first {
        "-h" | "--help" | "help" => {
            print_usage();
            ExitCode::SUCCESS
        }
        "list" | "--list" => {
            let mut lang = None;
            let mut i = 1usize;
            while i < args.len() {
                if args[i] == "--lang" {
                    lang = args.get(i + 1).map(String::as_str);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            run_list(lang)
        }
        "ambient" => {
            let root = args
                .get(1)
                .map_or_else(|| PathBuf::from("."), PathBuf::from);
            match ambient_sync::sync_rust_ambient(&root) {
                Ok(n) => {
                    println!("ambient clippy.toml files updated ({n} crates)");
                    ExitCode::SUCCESS
                }
                Err(msg) => {
                    eprintln!("{msg}");
                    ExitCode::FAILURE
                }
            }
        }
        "fixtures" => {
            let dir = args
                .get(1)
                .map_or_else(|| PathBuf::from("tests/fixtures"), PathBuf::from);
            run_fixtures(&dir)
        }
        "check" => {
            let mut root = PathBuf::from(".");
            let mut json = false;
            let mut i = 1usize;
            while i < args.len() {
                if args[i] == "--format" {
                    if args.get(i + 1).map(String::as_str) == Some("json") {
                        json = true;
                    }
                    i += 2;
                } else if args[i] == "--json" {
                    json = true;
                    i += 1;
                } else {
                    root = PathBuf::from(&args[i]);
                    i += 1;
                }
            }
            run_check(&root, json)
        }
        other => {
            if other.starts_with('-') {
                eprintln!("unknown flag: {other}");
                print_usage();
                ExitCode::FAILURE
            } else {
                let json = args.iter().any(|a| a == "--json")
                    || args
                        .windows(2)
                        .any(|w| w[0] == "--format" && w[1] == "json");
                run_check(Path::new(other), json)
            }
        }
    }
}
