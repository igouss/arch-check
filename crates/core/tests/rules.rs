use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

extern crate alloc;

use arch_check_core::ir::{Language, RepoSnapshot, Role, Unit};
use arch_check_core::{Lint, LintConfig, LintLevel, check_repo, lint_catalog};

fn base_unit(name: &str, language: Language, role: Role) -> Unit {
    Unit {
        name: String::from(name),
        manifest_path: String::from("manifest"),
        language,
        role: Some(role),
        context: Some(String::from("demo")),
        prod_deps: Vec::new(),
        is_tier0_file_unit: false,
        has_workspace_lints: true,
        has_tsconfig: true,
        src_test_files: Vec::new(),
    }
}

#[test]
fn graph_and_structure_lints_apply_identically_across_languages() {
    for lang in [Language::Rust, Language::TypeScript] {
        let app = base_unit("demo-app", lang, Role::App);
        let test_kit = base_unit("demo-test", lang, Role::Test);
        let mut domain = base_unit("demo-domain", lang, Role::Domain);
        domain.prod_deps = vec![
            String::from("demo-app"),
            String::from("demo-test"),
            String::from("unlisted-http"),
        ];
        domain.src_test_files = vec![String::from("src/model_test.rs")];

        let mut a = base_unit("cycle-a", lang, Role::Entry);
        a.prod_deps = vec![String::from("cycle-b")];
        let mut b = base_unit("cycle-b", lang, Role::Entry);
        b.prod_deps = vec![String::from("cycle-a")];

        let mut bad_meta = base_unit("bad-meta", lang, Role::Domain);
        bad_meta.role = None;

        let repo = RepoSnapshot {
            units: vec![app, test_kit, domain, a, b, bad_meta],
            domain_deps_allow: vec![String::from("serde")],
            ..RepoSnapshot::default()
        };

        let lints: BTreeSet<Lint> = check_repo(&repo).into_iter().map(|f| f.lint).collect();
        for expected in [
            Lint::MissingUnitMetadata,
            Lint::InlineCoreTests,
            Lint::ForbiddenWorkspaceDep,
            Lint::UnlistedDomainDep,
            Lint::CyclicDependency,
            Lint::TestDepInProd,
        ] {
            assert!(
                lints.contains(&expected),
                "expected {expected} for {lang:?}, got {lints:?}"
            );
        }
    }
}

#[test]
fn clippy_style_lint_levels_support_allow_warn_groups_and_deny_warnings() {
    let mut domain = base_unit("core", Language::Rust, Role::Domain);
    domain.prod_deps = vec![String::from("unlisted-http")];
    domain.src_test_files = vec![String::from("src/core_test.rs")];

    let mut cfg = LintConfig::default();
    assert!(cfg.apply("arch::dependencies", LintLevel::Allow).is_ok());
    assert!(cfg.apply("inline_core_tests", LintLevel::Warn).is_ok());
    assert!(cfg.apply("unknown_lint", LintLevel::Deny).is_err());

    let repo = RepoSnapshot {
        units: vec![domain.clone()],
        lint_config: cfg.clone(),
        ..RepoSnapshot::default()
    };
    let findings = check_repo(&repo);
    assert!(!findings.iter().any(|f| f.lint == Lint::UnlistedDomainDep));
    assert!(
        findings
            .iter()
            .any(|f| f.lint == Lint::InlineCoreTests && f.level == LintLevel::Warn)
    );

    assert!(cfg.apply("warnings", LintLevel::Deny).is_ok());
    let promoted = check_repo(&RepoSnapshot {
        units: vec![domain],
        lint_config: cfg,
        ..RepoSnapshot::default()
    });
    assert!(
        promoted
            .iter()
            .any(|f| f.lint == Lint::InlineCoreTests && f.level == LintLevel::Deny)
    );

    let catalog = lint_catalog();
    assert!(!catalog.is_empty());
    let mut seen = BTreeSet::new();
    for info in catalog {
        assert!(
            seen.insert(info.lint),
            "duplicate lint in catalog: {}",
            info.lint
        );
        assert_eq!(Lint::parse(info.lint.as_str()), Some(info.lint));
        assert_eq!(arch_check_core::rules::lint_info(info.lint), info);
    }
}
