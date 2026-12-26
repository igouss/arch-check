use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

extern crate alloc;

use arch_check_core::ir::{
    AmbientAuthority, BloodConfig, ConfinedRule, EntryExports, FactKind, Language, MarkdownDoc,
    RepoSnapshot, Role, SourceFact, Unit,
};
use arch_check_core::{RuleId, check_repo, render_rust_ambient, rule_catalog};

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

/// covers: F4.1, F4.2, F4.5
#[test]
fn graph_rules_apply_identically_across_any_language() {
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

        let rules: BTreeSet<RuleId> = check_repo(&repo).into_iter().map(|f| f.rule).collect();
        assert!(rules.contains(&RuleId::F4_1), "F4.1 missing for {lang:?}");
        assert!(rules.contains(&RuleId::F4_2), "F4.2 missing for {lang:?}");
        assert!(rules.contains(&RuleId::F4_5), "F4.5 missing for {lang:?}");
    }
}

/// covers: F1.1, F1.2, F2.3, F2.9, F3.1, F3.2, F3.3, F5.3
#[test]
fn source_fact_rules_enforce_full_parity_regardless_of_language() {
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
        ];

        let repo = RepoSnapshot {
            units: vec![unit],
            ambient_authorities: vec![AmbientAuthority {
                name: String::from("wall-clock"),
                globals: vec![String::from("clock.now")],
                ..AmbientAuthority::default()
            }],
            ..RepoSnapshot::default()
        };

        let rules: BTreeSet<RuleId> = check_repo(&repo).into_iter().map(|f| f.rule).collect();
        for expected in [
            RuleId::F1_1,
            RuleId::F1_2,
            RuleId::F2_3,
            RuleId::F2_9,
            RuleId::F3_1,
            RuleId::F3_2,
            RuleId::F3_3,
            RuleId::F5_3,
        ] {
            assert!(
                rules.contains(&expected),
                "expected {expected} for {lang:?}, got {rules:?}"
            );
        }
    }
}

/// covers: F7.6, F7.7, F7.8
#[test]
fn universal_doc_rules_validate_adrs_links_and_specs() {
    let mut existing = BTreeSet::new();
    existing.insert(String::from("README.md"));
    existing.insert(String::from("ARCHITECTURE.md"));
    existing.insert(String::from("docs/adr/D1-ok.md"));

    let repo = RepoSnapshot {
        existing_paths: existing,
        docs: vec![
            MarkdownDoc {
                path: String::from("ARCHITECTURE.md"),
                content: String::from("# Arch\n\n- [D1](docs/adr/D1-ok.md)\n"),
                is_adr: false,
                is_spec_readme: false,
                is_architecture_md: true,
            },
            MarkdownDoc {
                path: String::from("docs/adr/D1-ok.md"),
                content: String::from(
                    "# D1: Ok\n\n- **Status:** Accepted\n- **Date:** 2026-12-26\n\n## Decision\nUse X.\n\n## Revisit When\n- Y happens.\n\n## Trade-offs\n\n| A | B |\n| :--- | :--- |\n| 1 | 2 |\n",
                ),
                is_adr: true,
                is_spec_readme: false,
                is_architecture_md: false,
            },
            MarkdownDoc {
                path: String::from("spec/README.md"),
                content: String::from(
                    "# Spec\n\n- **`REQ-001`** Outcome.\n  - **`P1`** (invariant, covers `REQ-001`): ok.\n",
                ),
                is_adr: false,
                is_spec_readme: true,
                is_architecture_md: false,
            },
        ],
        ..RepoSnapshot::default()
    };

    let findings = check_repo(&repo);
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

/// covers: F5.3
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
    assert!(!rule_catalog().is_empty());
}

/// covers: F7.9
#[test]
fn doc_abstraction_rule_flags_implementation_details_and_preserves_identifiers() {
    let mut existing = BTreeSet::new();
    existing.insert(String::from("foundations/sim-seeds.txt"));

    let bad_repo = RepoSnapshot {
        existing_paths: existing,
        docs: vec![MarkdownDoc {
            path: String::from("README.md"),
            content: String::from(
                "# Service\n\n\
                 Binds `127.0.0.1:8787`.\n\
                 Creates `0o700` socket.\n\
                 Adapter is ~120 LOC.\n\
                 Reaches 100% parity.\n\
                 Expires in 15 minutes.\n\
                 Requires `v0.0.23`.\n\
                 Rejects bad origin with HTTP 403.\n",
            ),
            is_adr: false,
            is_spec_readme: false,
            is_architecture_md: false,
        }],
        ..RepoSnapshot::default()
    };

    let bad_findings: Vec<_> = check_repo(&bad_repo)
        .into_iter()
        .filter(|f| f.rule == RuleId::F7_9)
        .collect();
    assert_eq!(
        bad_findings.len(),
        8,
        "expected 8 F7.9 findings (seed file + 7 prose lines), got: {bad_findings:?}"
    );

    let clean_repo = RepoSnapshot {
        docs: vec![
            MarkdownDoc {
                path: String::from("ARCHITECTURE.md"),
                content: String::from(
                    "# 1. Architecture (Tier 0 / 1 / 2)\n\n\
                     See `F1.1`–`F7.9`, `WSP-001`, `INV-GUI-1`, `P1`, `PH3`, `S5`, `D1`, `Q1`, `Layer 3`, `Stage 01`, §6.1, and 3D viewers.\n\
                     - **Date:** 2026-12-26\n",
                ),
                is_adr: false,
                is_spec_readme: false,
                is_architecture_md: true,
            },
            MarkdownDoc {
                path: String::from("CHANGELOG.md"),
                content: String::from("## [1.0.0] - 2026-12-24\n- Initial release (100% passing).\n"),
                is_adr: false,
                is_spec_readme: false,
                is_architecture_md: false,
            },
        ],
        ..RepoSnapshot::default()
    };

    let clean_findings: Vec<_> = check_repo(&clean_repo)
        .into_iter()
        .filter(|f| f.rule == RuleId::F7_9)
        .collect();
    assert!(
        clean_findings.is_empty(),
        "unexpected F7.9 false positives: {clean_findings:?}"
    );
}

