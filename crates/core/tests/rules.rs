use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

extern crate alloc;

use arch_check_core::ir::{
    ExternalPathDep, Language, ManifestIssue, RepoSnapshot, Role, Unit, UnitKind,
};
use arch_check_core::rules::WarningMode;
use arch_check_core::{Lint, LintConfig, LintLevel, check_repo, lint_catalog};

fn unit_kind_for(language: Language) -> UnitKind {
    match language {
        Language::Rust => UnitKind::RustCrate {
            has_workspace_lints: true,
        },
        Language::TypeScript => UnitKind::TypeScriptPackage { has_tsconfig: true },
    }
}

fn base_unit(name: &str, language: Language, role: Role) -> Unit {
    Unit {
        name: String::from(name),
        manifest_path: String::from("manifest"),
        kind: unit_kind_for(language),
        role: Some(role),
        context: Some(String::from("demo")),
        prod_deps: Vec::new(),
        src_test_files: Vec::new(),
    }
}

fn domain_with_violations() -> Unit {
    let mut domain = base_unit("core", Language::Rust, Role::Domain);
    domain.prod_deps = vec![String::from("unlisted-http")];
    domain.src_test_files = vec![String::from("src/core_test.rs")];
    domain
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
            metadata_issues: vec![ManifestIssue {
                path: String::from("manifest"),
                message: String::from("unknown field"),
            }],
            scope_issues: vec![ManifestIssue {
                path: String::from("tsconfig.json"),
                message: String::from("checks zero files"),
            }],
            external_path_deps: vec![ExternalPathDep {
                manifest_path: String::from("manifest"),
                dep_name: String::from("outside"),
                raw_path: String::from("../outside"),
            }],
            ..RepoSnapshot::default()
        };

        let lints: BTreeSet<Lint> = check_repo(&repo).into_iter().map(|f| f.lint).collect();
        for expected in [
            Lint::MissingUnitMetadata,
            Lint::InvalidArchMetadata,
            Lint::UncheckedScope,
            Lint::InlineCoreTests,
            Lint::ForbiddenWorkspaceDep,
            Lint::UnlistedDomainDep,
            Lint::StaleDomainDep,
            Lint::ExternalPathDep,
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
fn group_allow_silences_dependencies_and_single_lint_warn_demotes_structure() {
    let mut cfg = LintConfig::default();
    assert!(cfg.apply("arch::dependencies", LintLevel::Allow).is_ok());
    assert!(cfg.apply("inline_core_tests", LintLevel::Warn).is_ok());
    assert!(cfg.apply("unknown_lint", LintLevel::Deny).is_err());

    let findings = check_repo(&RepoSnapshot {
        units: vec![domain_with_violations()],
        lint_config: cfg,
        ..RepoSnapshot::default()
    });
    assert!(!findings.iter().any(|f| f.lint == Lint::UnlistedDomainDep));
    assert!(
        findings
            .iter()
            .any(|f| f.lint == Lint::InlineCoreTests && f.level == LintLevel::Warn)
    );
}

#[test]
fn warning_mode_deny_promotes_warnings_and_allow_silences_warnings() {
    let mut deny_cfg = LintConfig {
        warnings: WarningMode::Deny,
        ..LintConfig::default()
    };
    assert!(deny_cfg.apply("arch::dependencies", LintLevel::Allow).is_ok());
    assert!(deny_cfg.apply("inline_core_tests", LintLevel::Warn).is_ok());

    let promoted = check_repo(&RepoSnapshot {
        units: vec![domain_with_violations()],
        lint_config: deny_cfg,
        ..RepoSnapshot::default()
    });
    assert!(
        promoted
            .iter()
            .any(|f| f.lint == Lint::InlineCoreTests && f.level == LintLevel::Deny)
    );

    let mut allow_cfg = LintConfig {
        warnings: WarningMode::Allow,
        ..LintConfig::default()
    };
    assert!(allow_cfg.apply("arch::dependencies", LintLevel::Allow).is_ok());
    assert!(allow_cfg.apply("inline_core_tests", LintLevel::Warn).is_ok());

    let silenced = check_repo(&RepoSnapshot {
        units: vec![domain_with_violations()],
        lint_config: allow_cfg,
        ..RepoSnapshot::default()
    });
    assert!(silenced.is_empty());
}

#[test]
fn lint_catalog_entries_round_trip_without_duplicates() {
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

#[test]
fn duplicate_unit_names_are_rejected() {
    let a = base_unit("dup", Language::Rust, Role::Domain);
    let b = base_unit("dup", Language::Rust, Role::Entry);
    let findings = check_repo(&RepoSnapshot {
        units: vec![a, b],
        ..RepoSnapshot::default()
    });
    assert!(
        findings
            .iter()
            .any(|f| f.lint == Lint::InvalidArchMetadata && f.level == LintLevel::Deny),
        "expected duplicate unit name finding, got {findings:#?}"
    );
}
