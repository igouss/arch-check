use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

extern crate alloc;

use arch_check_core::ir::{
    AmbientAuthority, BloodConfig, ConfinedRule, EntryExports, FactKind, Language, RepoSnapshot,
    Role, SourceFact, Unit,
};
use arch_check_core::{Lint, LintConfig, LintLevel, check_repo, lint_catalog, render_rust_ambient};

fn base_unit(name: &str, language: Language, role: Role) -> Unit {
    Unit {
        name: String::from(name),
        manifest_path: String::from("manifest"),
        dir_path: String::from(name),
        language,
        role: Some(role),
        raw_role: Some(String::from(role.as_str())),
        context: Some(String::from("demo")),
        port: None,
        calls: None,
        contexts: Vec::new(),
        ffi_adr: None,
        max_pub_items: None,
        prod_deps: Vec::new(),
        dev_deps: Vec::new(),
        caps: Vec::new(),
        is_tier0_file_unit: false,
        has_workspace_lints: true,
        has_tsconfig: true,
        require_no_std: true,
        has_no_std: Some(true),
        has_extern_std: false,
        lib_path: Some(String::from("src/lib.rs")),
        clippy_toml_path: None,
        clippy_toml_content: None,
        entry_exports: Vec::new(),
        src_test_files: Vec::new(),
        facts: Vec::new(),
    }
}

#[test]
fn graph_lints_apply_identically_across_any_language() {
    for lang in [
        Language::Rust,
        Language::TypeScript,
        Language::Blood,
        Language::Custom(String::from("go")),
    ] {
        let app = base_unit("demo-app", lang.clone(), Role::App);
        let mut domain = base_unit("demo-domain", lang.clone(), Role::Domain);
        domain.prod_deps = vec![
            String::from("demo-app"),
            String::from("unlisted-http"),
            String::from("sqlx-postgres"),
        ];

        let repo = RepoSnapshot {
            units: vec![app, domain],
            domain_deps_allow: vec![String::from("serde")],
            confined_rules: vec![ConfinedRule {
                pattern: String::from("sqlx*"),
                adapter: String::from("pg-store"),
            }],
            blood_config: BloodConfig::default(),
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
            lints.contains(&Lint::LeakedConfinedDep),
            "leaked_confined_dep missing for {lang:?}"
        );
    }
}

#[test]
fn source_fact_lints_enforce_full_parity_regardless_of_language() {
    for lang in [
        Language::Rust,
        Language::TypeScript,
        Language::Blood,
        Language::Custom(String::from("python")),
    ] {
        let mut unit = base_unit("core", lang.clone(), Role::Domain);
        unit.max_pub_items = Some(2);
        unit.entry_exports = vec![EntryExports {
            path: String::from("src/index"),
            count: 3,
        }];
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
            SourceFact {
                kind: FactKind::AmbientRef,
                path: String::from("src/a"),
                line: 7,
                detail: String::from("clock.now"),
            },
            SourceFact {
                kind: FactKind::ImplComment,
                path: String::from("src/a"),
                line: 8,
                detail: String::from("comment"),
            },
        ];

        let repo = RepoSnapshot {
            units: vec![unit],
            ambient_authorities: vec![AmbientAuthority {
                name: String::from("wall-clock"),
                globals: vec![String::from("clock.now")],
                ..AmbientAuthority::default()
            }],
            test_facts: vec![SourceFact {
                kind: FactKind::TestReadsRepo,
                path: String::from("tests/a"),
                line: 3,
                detail: String::from("read(\"src/a\")"),
            }],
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
            Lint::ExcessivePublicApi,
            Lint::UngrantedAmbientAuthority,
            Lint::TestReadsRepoFiles,
            Lint::ImplementationComment,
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
    unit.max_pub_items = Some(1);
    unit.entry_exports = vec![EntryExports {
        path: String::from("src/lib.rs"),
        count: 4,
    }];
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
    ];

    let mut cfg = LintConfig::default();
    assert!(cfg.apply("arch::purity", LintLevel::Allow).is_ok());
    assert!(cfg.apply("excessive_public_api", LintLevel::Warn).is_ok());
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
            .any(|f| f.lint == Lint::ExcessivePublicApi && f.level == LintLevel::Warn)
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
            .any(|f| f.lint == Lint::ExcessivePublicApi && f.level == LintLevel::Deny)
    );
}

#[test]
fn rust_ambient_renderer_excludes_granted_authorities() {
    let auths = vec![AmbientAuthority {
        name: String::from("wall-clock"),
        paths: vec![String::from("std::time::SystemTime::now")],
        types: vec![String::from("std::fs::File")],
        granted: vec![String::from("clock-adapter")],
        ..AmbientAuthority::default()
    }];

    let denied = render_rust_ambient("demo-domain", &auths);
    assert!(denied.contains("std::time::SystemTime::now"));
    assert!(denied.contains("std::fs::File"));

    let granted = render_rust_ambient("clock-adapter", &auths);
    assert!(!granted.contains("std::time::SystemTime::now"));
    assert!(!granted.contains("std::fs::File"));
    assert_eq!(lint_catalog().len(), 20);
}
