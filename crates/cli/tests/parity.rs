use std::fs;
use std::path::{Path, PathBuf};

use arch_check::{run_args, scan_repo};
use arch_check_core::{Lint, LintLevel, check_repo, lint_catalog};

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .canonicalize()
        .expect("canonical fixtures root")
}

fn case_fixture(name: &str) -> PathBuf {
    let path = fixtures_root().join("cases").join(name);
    assert!(path.is_dir(), "missing fixture dir {}", path.display());
    path
}

fn collect_fixture_dirs(dir: &Path, out: &mut Vec<(Lint, PathBuf)>) {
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
        if let Some(lint) = Lint::parse(name) {
            out.push((lint, path));
        } else {
            collect_fixture_dirs(&path, out);
        }
    }
}

#[test]
fn all_cross_language_negative_fixtures_fail_with_expected_lints() {
    let fixtures_dir = fixtures_root();
    let mut fixtures = Vec::new();
    for suite in ["rust", "typescript", "tier0"] {
        collect_fixture_dirs(&fixtures_dir.join(suite), &mut fixtures);
    }
    assert_eq!(
        fixtures.len(),
        29,
        "expected 29 negative fixtures (13 rust + 13 typescript + 3 tier0), got {}",
        fixtures.len()
    );

    for (expected_lint, fixture_path) in &fixtures {
        let findings = check_repo(&scan_repo(fixture_path));
        assert!(
            findings
                .iter()
                .any(|f| f.lint == *expected_lint && f.level == LintLevel::Deny),
            "expected fixture {} to fail with arch::{expected_lint}, got:\n{findings:#?}",
            fixture_path.display()
        );
    }

    for info in lint_catalog() {
        for suite in ["rust", "typescript"] {
            assert!(
                fixtures_dir.join(suite).join(info.lint.as_str()).is_dir(),
                "missing {suite} negative fixture for arch::{}",
                info.lint
            );
        }
    }
}

#[test]
fn ast_extractors_avoid_false_positives_on_strings_comments_and_properties() {
    let fixture = case_fixture("false_positives_clean");
    let findings = check_repo(&scan_repo(&fixture));
    assert!(
        findings.is_empty(),
        "false positives found:\n{findings:#?}"
    );

    let fixture_str = fixture.to_str().expect("utf-8 fixture path");
    let out = run_args(["check", fixture_str, "--format", "json"]);
    assert!(
        out.ok,
        "json check failed:\nstdout: {}\nstderr: {}",
        out.stdout, out.stderr
    );
    assert!(out.stdout.contains("\"ok\": true"));
}

#[test]
fn rust_workspace_outside_crates_and_renamed_deps_are_checked() {
    let fixture = case_fixture("rust_workspace_renamed_dep");
    let findings = check_repo(&scan_repo(&fixture));

    assert!(
        findings.iter().any(|f| {
            f.lint == Lint::UnlistedDomainDep
                && f.level == LintLevel::Deny
                && f.path == "core-pkg/Cargo.toml"
                && f.message.contains("reqwest")
        }),
        "expected unlisted_domain_dep naming reqwest, got:\n{findings:#?}"
    );
}

#[test]
fn rust_std_pure_opt_in_and_cfg_doctest_pass_without_false_positives() {
    let fixture = case_fixture("rust_std_pure_doctest");
    let findings = check_repo(&scan_repo(&fixture));

    assert!(
        findings.is_empty(),
        "unexpected failure on std-pure + #[cfg(doctest)]:\n{findings:#?}"
    );
}

#[test]
fn clippy_style_cli_flags_toml_config_and_explain_work_end_to_end() {
    let fixture = case_fixture("clippy_flags_warn");
    let fixture_str = fixture.to_str().expect("utf-8 fixture path");

    let warn_run = run_args(["check", fixture_str]);
    assert!(warn_run.ok, "warn should pass: {}", warn_run.stderr);
    assert!(
        warn_run.stderr.contains("warning[arch::async_in_domain]"),
        "expected warning diagnostic: {}",
        warn_run.stderr
    );

    let deny_warn = run_args(["check", fixture_str, "-D", "warnings"]);
    assert!(!deny_warn.ok, "-D warnings must fail on warnings");
    assert!(deny_warn.stderr.contains("error[arch::async_in_domain]"));

    let allow_run = run_args(["check", fixture_str, "-A", "arch::purity"]);
    assert!(allow_run.ok);
    assert!(allow_run.stderr.trim().is_empty());

    let explain = run_args(["explain", "impure_core"]);
    assert!(explain.ok);
    assert!(explain.stdout.contains("Lint:        arch::impure_core"));
    assert!(explain.stdout.contains("Group:       arch::purity"));
}

#[test]
fn unscoped_test_io_blocks_repo_reads_writes_and_generated_sources_while_allowing_fixtures_resources_and_scratch() {
    let fixture = case_fixture("unscoped_test_io_scope");
    let findings = check_repo(&scan_repo(&fixture));

    assert!(
        !findings
            .iter()
            .any(|f| f.path.starts_with("crates/clean") || f.path.starts_with("packages/clean-ts")),
        "false positive on clean units/tests:\n{findings:#?}"
    );
    for (path, line) in [
        ("crates/bad/tests/bad.rs", 2),
        ("crates/bad/tests/bad.rs", 8),
        ("crates/bad/tests/bad.rs", 9),
        ("crates/bad/tests/bad.rs", 11),
        ("crates/bad/tests/bad.rs", 13),
        ("crates/bad/tests/bad.rs", 15),
        ("packages/bad-ts/tests/bad.test.ts", 5),
        ("packages/bad-ts/tests/bad.test.ts", 6),
        ("packages/bad-ts/tests/bad.test.ts", 7),
        ("packages/bad-ts/tests/bad.test.ts", 8),
        ("packages/bad-ts/tests/bad.test.ts", 10),
    ] {
        assert!(
            findings.iter().any(|f| {
                f.lint == Lint::UnscopedTestIo
                    && f.level == LintLevel::Deny
                    && f.path == path
                    && f.line == Some(line)
            }),
            "missing expected arch::unscoped_test_io at {path}:{line}:\n{findings:#?}"
        );
    }
}
