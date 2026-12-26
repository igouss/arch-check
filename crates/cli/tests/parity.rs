use std::fs;
use std::path::{Path, PathBuf};

use arch_check::scan_repo;
use arch_check_core::rules::{LintGroup, lint_info};
use arch_check_core::{Lint, LintLevel, check_repo, lint_catalog};

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .canonicalize()
        .expect("canonical fixtures root")
}

fn case_fixture(rel: &str) -> PathBuf {
    let path = fixtures_root().join("cases").join(rel);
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
        let mut suite_fixtures = Vec::new();
        collect_fixture_dirs(&fixtures_dir.join(suite), &mut suite_fixtures);
        assert!(
            !suite_fixtures.is_empty(),
            "expected at least one negative fixture in {suite}"
        );
        fixtures.extend(suite_fixtures);
    }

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
fn clean_fixtures_pass_without_false_positives() {
    for rel in [
        "false_positives_clean",
        "rust_std_pure_doctest",
        "unscoped_test_io/clean",
    ] {
        let fixture = case_fixture(rel);
        let findings = check_repo(&scan_repo(&fixture));
        assert!(
            findings.is_empty(),
            "unexpected findings in {rel}:\n{findings:#?}"
        );
    }
}

#[test]
fn rust_workspace_outside_crates_and_renamed_deps_are_checked() {
    let fixture = case_fixture("rust_workspace_renamed_dep");
    let findings = check_repo(&scan_repo(&fixture));

    assert!(
        findings
            .iter()
            .any(|f| f.lint == Lint::UnlistedDomainDep && f.level == LintLevel::Deny),
        "expected arch::unlisted_domain_dep, got:\n{findings:#?}"
    );
}

#[test]
fn toml_lint_config_and_level_overrides_work() {
    let mut snapshot = scan_repo(&case_fixture("clippy_flags_warn"));

    let warn_findings = check_repo(&snapshot);
    assert!(
        warn_findings
            .iter()
            .any(|f| f.lint == Lint::AsyncInDomain && f.level == LintLevel::Warn),
        "expected warning finding, got:\n{warn_findings:#?}"
    );

    snapshot.lint_config.apply("warnings", LintLevel::Deny).unwrap();
    let deny_findings = check_repo(&snapshot);
    assert!(
        deny_findings
            .iter()
            .any(|f| f.lint == Lint::AsyncInDomain && f.level == LintLevel::Deny),
        "expected warning promoted to error, got:\n{deny_findings:#?}"
    );

    snapshot
        .lint_config
        .apply("arch::purity", LintLevel::Allow)
        .unwrap();
    assert!(check_repo(&snapshot).is_empty());

    let info = lint_info(Lint::ImpureCore);
    assert_eq!(info.lint, Lint::ImpureCore);
    assert_eq!(info.group, LintGroup::Purity);
}

#[test]
fn unscoped_test_io_blocks_writes_mutations_and_generated_sources() {
    for rel in [
        "unscoped_test_io/rust_mutates_fixture",
        "unscoped_test_io/rust_writes_cwd",
        "unscoped_test_io/rust_generates_source",
        "unscoped_test_io/ts_mutates_resource",
        "unscoped_test_io/ts_writes_cwd",
        "unscoped_test_io/ts_generates_source",
    ] {
        let fixture = case_fixture(rel);
        let findings = check_repo(&scan_repo(&fixture));
        assert!(
            findings
                .iter()
                .any(|f| f.lint == Lint::UnscopedTestIo && f.level == LintLevel::Deny),
            "expected arch::unscoped_test_io in {rel}, got:\n{findings:#?}"
        );
    }
}
