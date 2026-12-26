use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

extern crate alloc;

use arch_check_core::ir::{FactKind, Language, RepoSnapshot, Role, SourceFact, Unit};
use arch_check_core::{Lint, LintConfig, LintLevel, check_repo, lint_catalog};

fn base_unit(name: &str, language: Language, role: Role) -> Unit {
    Unit {
        name: String::from(name),
        manifest_path: String::from("manifest"),
        language,
        role: Some(role),
        context: Some(String::from("demo")),
        ffi_adr: None,
        prod_deps: Vec::new(),
        is_tier0_file_unit: false,
        has_workspace_lints: true,
        has_tsconfig: true,
        require_no_std: true,
        has_no_std: Some(true),
        has_extern_std: false,
        lib_path: Some(String::from("src/lib.rs")),
        src_test_files: Vec::new(),
        facts: Vec::new(),
    }
}

#[test]
fn graph_lints_apply_identically_across_languages() {
    for lang in [Language::Rust, Language::TypeScript] {
        let app = base_unit("demo-app", lang, Role::App);
        let test_kit = base_unit("demo-test", lang, Role::Test);
        let mut domain = base_unit("demo-domain", lang, Role::Domain);
        domain.prod_deps = vec![
            String::from("demo-app"),
            String::from("demo-test"),
            String::from("unlisted-http"),
        ];

        let repo = RepoSnapshot {
            units: vec![app, test_kit, domain],
            domain_deps_allow: vec![String::from("serde")],
            ..RepoSnapshot::default()
        };

        let lints: BTreeSet<Lint> = check_repo(&repo).into_iter().map(|f| f.lint).collect();
        assert!(
            lints.contains(&Lint::ForbiddenWorkspaceDep),
            "forbidden_workspace_dep missing for {lang:?}"
        );
        assert!(
            lints.contains(&Lint::UnlistedDomainDep),
            "unlisted_domain_dep missing for {lang:?}"
        );
        assert!(
            lints.contains(&Lint::TestDepInProd),
            "test_dep_in_prod missing for {lang:?}"
        );
    }
}

#[test]
fn source_fact_lints_enforce_full_parity_across_languages() {
    for lang in [Language::Rust, Language::TypeScript] {
        let mut unit = base_unit("core", lang, Role::Domain);
        unit.facts = vec![
            SourceFact {
                kind: FactKind::HostImport,
                path: String::from("src/a"),
                line: 1,
                detail: String::from("os"),
            },
            SourceFact {
                kind: FactKind::UnsafeEscape,
                path: String::from("src/a"),
                line: 2,
                detail: String::from("any"),
            },
            SourceFact {
                kind: FactKind::ConsoleOutput,
                path: String::from("src/a"),
                line: 3,
                detail: String::from("print"),
            },
            SourceFact {
                kind: FactKind::AsyncConstruct,
                path: String::from("src/a"),
                line: 4,
                detail: String::from("async"),
            },
            SourceFact {
                kind: FactKind::LintSuppression,
                path: String::from("src/a"),
                line: 5,
                detail: String::from("ignore"),
            },
            SourceFact {
                kind: FactKind::Deprecation,
                path: String::from("src/a"),
                line: 6,
                detail: String::from("@deprecated"),
            },
        ];

        let repo = RepoSnapshot {
            units: vec![unit],
            test_facts: vec![
                SourceFact {
                    kind: FactKind::UnscopedTestIo,
                    path: String::from("tests/a"),
                    line: 3,
                    detail: String::from("read(\"src/a\")"),
                },
                SourceFact {
                    kind: FactKind::TestSpawnsProcess,
                    path: String::from("tests/a"),
                    line: 4,
                    detail: String::from("Command::new"),
                },
            ],
            ..RepoSnapshot::default()
        };

        let lints: BTreeSet<Lint> = check_repo(&repo).into_iter().map(|f| f.lint).collect();
        for expected in [
            Lint::ImpureCore,
            Lint::UnsafeEscape,
            Lint::ConsoleOutputInCore,
            Lint::AsyncInDomain,
            Lint::SilentLintSuppression,
            Lint::CompatShim,
            Lint::UnscopedTestIo,
            Lint::TestSpawnsProcess,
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
    let mut unit = base_unit("core", Language::Rust, Role::Domain);
    unit.facts = vec![
        SourceFact {
            kind: FactKind::AsyncConstruct,
            path: String::from("src/lib.rs"),
            line: 2,
            detail: String::from("async"),
        },
        SourceFact {
            kind: FactKind::Deprecation,
            path: String::from("src/lib.rs"),
            line: 3,
            detail: String::from("#[deprecated]"),
        },
        SourceFact {
            kind: FactKind::LintSuppression,
            path: String::from("src/lib.rs"),
            line: 4,
            detail: String::from("#[allow(dead_code)]"),
        },
    ];

    let mut cfg = LintConfig::default();
    assert!(cfg.apply("arch::purity", LintLevel::Allow).is_ok());
    assert!(cfg.apply("silent_lint_suppression", LintLevel::Warn).is_ok());
    assert!(cfg.apply("unknown_lint", LintLevel::Deny).is_err());

    let repo = RepoSnapshot {
        units: vec![unit.clone()],
        lint_config: cfg.clone(),
        ..RepoSnapshot::default()
    };
    let findings = check_repo(&repo);
    assert!(!findings.iter().any(|f| f.lint == Lint::AsyncInDomain));
    assert!(
        findings
            .iter()
            .any(|f| f.lint == Lint::SilentLintSuppression && f.level == LintLevel::Warn)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.lint == Lint::CompatShim && f.level == LintLevel::Deny)
    );

    assert!(cfg.apply("warnings", LintLevel::Deny).is_ok());
    let promoted = check_repo(&RepoSnapshot {
        units: vec![unit],
        lint_config: cfg,
        ..RepoSnapshot::default()
    });
    assert!(
        promoted
            .iter()
            .any(|f| f.lint == Lint::SilentLintSuppression && f.level == LintLevel::Deny)
    );

    let catalog = lint_catalog();
    assert!(!catalog.is_empty());
    let mut seen = BTreeSet::new();
    for info in catalog {
        assert!(seen.insert(info.lint), "duplicate lint in catalog: {}", info.lint);
        assert_eq!(Lint::parse(info.lint.as_str()), Some(info.lint));
        assert_eq!(arch_check_core::rules::lint_info(info.lint), info);
    }
}
