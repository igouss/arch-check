use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use arch_check_core::{Lint, lint_catalog};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_arch-check"))
}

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
        let output = Command::new(bin())
            .arg("check")
            .arg(fixture_path)
            .output()
            .expect("run check on fixture");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "expected fixture {} to fail with arch::{expected_lint}",
            fixture_path.display()
        );
        let needle = format!("error[arch::{expected_lint}]");
        assert!(
            stderr.contains(&needle),
            "expected fixture {} to report {needle}, got:\n{stderr}",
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
fn ast_extractors_avoid_false_positives_on_strings_comments_and_private_items() {
    let fixture = case_fixture("false_positives_clean");
    let output = Command::new(bin())
        .arg("check")
        .arg(&fixture)
        .arg("--format")
        .arg("json")
        .output()
        .expect("run check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "false positives found:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(stdout.contains("\"ok\": true"));
}

#[test]
fn rust_workspace_outside_crates_and_renamed_deps_are_checked() {
    let fixture = case_fixture("rust_workspace_renamed_dep");
    let output = Command::new(bin())
        .arg("check")
        .arg(&fixture)
        .output()
        .expect("run root ws check");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success());
    assert!(
        stderr.contains("error[arch::unlisted_domain_dep] core-pkg/Cargo.toml")
            && stderr.contains("reqwest"),
        "expected unlisted_domain_dep naming reqwest, got: {stderr}"
    );
}

#[test]
fn rust_std_pure_opt_in_and_cfg_doctest_pass_without_false_positives() {
    let fixture = case_fixture("rust_std_pure_doctest");
    let output = Command::new(bin())
        .arg("check")
        .arg(&fixture)
        .output()
        .expect("run doctest check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "unexpected failure on std-pure + #[cfg(doctest)]:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn clippy_style_cli_flags_toml_config_and_explain_work_end_to_end() {
    let fixture = case_fixture("clippy_flags_warn");
    let fixture_str = fixture.to_str().expect("utf-8 fixture path");

    let warn_run = Command::new(bin())
        .arg("check")
        .arg(&fixture)
        .output()
        .expect("run warn check");
    let warn_stderr = String::from_utf8_lossy(&warn_run.stderr);
    assert!(warn_run.status.success(), "warn should pass: {warn_stderr}");
    assert!(
        warn_stderr.contains("warning[arch::async_in_domain]"),
        "expected warning diagnostic: {warn_stderr}"
    );

    let deny_warn = Command::new(bin())
        .args(["check", fixture_str, "-D", "warnings"])
        .output()
        .expect("run -D warnings");
    assert!(
        !deny_warn.status.success(),
        "-D warnings must fail on warnings"
    );
    assert!(
        String::from_utf8_lossy(&deny_warn.stderr).contains("error[arch::async_in_domain]")
    );

    let allow_run = Command::new(bin())
        .args(["check", fixture_str, "-A", "arch::purity"])
        .output()
        .expect("run -A purity");
    assert!(allow_run.status.success());
    assert!(String::from_utf8_lossy(&allow_run.stderr).trim().is_empty());

    let explain = Command::new(bin())
        .args(["explain", "impure_core"])
        .output()
        .expect("run explain");
    let explain_out = String::from_utf8_lossy(&explain.stdout);
    assert!(explain.status.success());
    assert!(explain_out.contains("Lint:        arch::impure_core"));
    assert!(explain_out.contains("Group:       arch::purity"));
}

#[test]
fn unscoped_test_io_blocks_repo_reads_writes_and_generated_sources_while_allowing_fixtures_resources_and_scratch() {
    let fixture = case_fixture("unscoped_test_io_scope");
    let output = Command::new(bin())
        .arg("check")
        .arg(&fixture)
        .output()
        .expect("run unscoped_test_io check");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success());
    assert!(
        !stderr.contains("crates/clean") && !stderr.contains("packages/clean-ts"),
        "false positive on clean units/tests: {stderr}"
    );
    for expected in [
        "error[arch::unscoped_test_io] crates/bad/tests/bad.rs:2",
        "error[arch::unscoped_test_io] crates/bad/tests/bad.rs:8",
        "error[arch::unscoped_test_io] crates/bad/tests/bad.rs:9",
        "error[arch::unscoped_test_io] crates/bad/tests/bad.rs:11",
        "error[arch::unscoped_test_io] crates/bad/tests/bad.rs:13",
        "error[arch::unscoped_test_io] crates/bad/tests/bad.rs:15",
        "error[arch::unscoped_test_io] packages/bad-ts/tests/bad.test.ts:5",
        "error[arch::unscoped_test_io] packages/bad-ts/tests/bad.test.ts:6",
        "error[arch::unscoped_test_io] packages/bad-ts/tests/bad.test.ts:7",
        "error[arch::unscoped_test_io] packages/bad-ts/tests/bad.test.ts:8",
        "error[arch::unscoped_test_io] packages/bad-ts/tests/bad.test.ts:10",
    ] {
        assert!(
            stderr.contains(expected),
            "missing expected diagnostic `{expected}`:\n{stderr}"
        );
    }
}
