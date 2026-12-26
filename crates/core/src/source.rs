use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ambient::render_rust_ambient;
use crate::ir::{AmbientAuthority, FactKind, Language, RepoSnapshot, Role, SourceFact, Unit};
use crate::rules::{Finding, RuleId};

pub const DEFAULT_MAX_PUB_ITEMS: usize = 12;

pub fn check_sources(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    for unit in &repo.units {
        let Some(role) = unit.role else {
            continue;
        };

        check_unit_purity_and_surface(unit, role, findings);
        check_unit_facts(unit, role, repo, findings);
        check_unit_ambient_config(unit, role, &repo.ambient_authorities, findings);
    }
}

fn check_unit_purity_and_surface(unit: &Unit, role: Role, findings: &mut Vec<Finding>) {
    if role.is_pure_core() {
        match unit.language {
            Language::Rust => {
                if !unit.is_tier0_file_unit
                    && unit.require_no_std
                    && let Some(has_no_std) = unit.has_no_std
                    && (!has_no_std || unit.has_extern_std)
                {
                    let path = unit
                        .lib_path
                        .clone()
                        .unwrap_or_else(|| unit.manifest_path.clone());
                    findings.push(Finding {
                        rule: RuleId::F1_1,
                        path,
                        line: None,
                        message: String::from(
                            "Declare `#![no_std]` and remove any `extern crate std`.",
                        ),
                    });
                }
            }
            Language::Blood => {
                if !unit.caps.is_empty() {
                    findings.push(Finding {
                        rule: RuleId::F1_1,
                        path: unit.manifest_path.clone(),
                        line: None,
                        message: format!(
                            "Pure {} package must declare `caps: []` (found: {}).",
                            role.as_str(),
                            unit.caps.join(", ")
                        ),
                    });
                }
            }
            Language::TypeScript | Language::Custom(_) => {}
        }
    }

    if matches!(role, Role::Domain | Role::Kit) {
        for test_file in &unit.src_test_files {
            findings.push(Finding {
                rule: RuleId::F2_12,
                path: test_file.clone(),
                line: None,
                message: String::from(
                    "Move domain/kit tests out of `src/` into the unit's `tests/` directory.",
                ),
            });
        }
    }

    if role.is_api_budgeted() {
        let limit = unit.max_pub_items.unwrap_or(DEFAULT_MAX_PUB_ITEMS);
        for entry in &unit.entry_exports {
            if entry.count > limit {
                findings.push(Finding {
                    rule: RuleId::F3_3,
                    path: entry.path.clone(),
                    line: None,
                    message: format!(
                        "Public API exceeds limit ({} > {limit}); keep internals private and expose only a minimal public boundary.",
                        entry.count
                    ),
                });
            }
        }
    }
}

fn has_ffi_adr(unit: &Unit, repo: &RepoSnapshot) -> bool {
    let Some(adr_id) = unit.ffi_adr.as_deref() else {
        return false;
    };
    let prefix = format!("docs/adr/{adr_id}-");
    repo.docs
        .iter()
        .any(|doc| doc.is_adr && doc.path.starts_with(&prefix))
}

fn check_unit_facts(
    unit: &Unit,
    role: Role,
    repo: &RepoSnapshot,
    findings: &mut Vec<Finding>,
) {
    let authorities = &repo.ambient_authorities;
    let ffi_exempt = has_ffi_adr(unit, repo);
    for fact in &unit.facts {
        match fact.kind {
            FactKind::HostImport => {
                if role.is_pure_core() {
                    findings.push(Finding {
                        rule: RuleId::F1_1,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove host/OS import `{}` from pure {} unit.",
                            fact.detail,
                            role.as_str()
                        ),
                    });
                }
            }
            FactKind::HostGlobal => {
                if role.is_pure_core() {
                    findings.push(Finding {
                        rule: RuleId::F1_1,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove host global access `{}` from pure {} unit.",
                            fact.detail,
                            role.as_str()
                        ),
                    });
                }
            }
            FactKind::UnsafeEscape => {
                if role != Role::Checks && !ffi_exempt {
                    findings.push(Finding {
                        rule: RuleId::F1_2,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove unsafe or unsound escape `{}`; replace with a safe concrete type or declare `ffi_adr = \"D<N>\"` backed by `docs/adr/D<N>-*.md`.",
                            fact.detail
                        ),
                    });
                }
            }
            FactKind::ConsoleOutput => {
                if role.is_core_no_console() {
                    findings.push(Finding {
                        rule: RuleId::F2_3,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove console/stdio output `{}` from {}; emit telemetry in adapters/runtime.",
                            fact.detail,
                            role.as_str()
                        ),
                    });
                }
            }
            FactKind::AsyncConstruct => {
                if role == Role::Domain {
                    findings.push(Finding {
                        rule: RuleId::F2_9,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Keep domain synchronous (found `{}`); move async effects to ports/app.",
                            fact.detail
                        ),
                    });
                }
            }
            FactKind::InlineTest => {
                if matches!(role, Role::Domain | Role::Kit) {
                    findings.push(Finding {
                        rule: RuleId::F2_12,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: String::from(
                            "Move inline domain/kit tests out of `src/` into `tests/`.",
                        ),
                    });
                }
            }
            FactKind::LintSuppression => {
                if role.is_pure_core() {
                    findings.push(Finding {
                        rule: RuleId::F3_1,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove silent lint/type suppression `{}` from {} `src/`.",
                            fact.detail,
                            role.as_str()
                        ),
                    });
                }
            }
            FactKind::Deprecation => {
                if role != Role::Checks {
                    findings.push(Finding {
                        rule: RuleId::F3_2,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: String::from(
                            "Refactor all callers and delete obsolete symbols instead of leaving deprecation/compat shims.",
                        ),
                    });
                }
            }
            FactKind::AmbientImport | FactKind::AmbientRef => {
                if role.is_ambient_scoped() && !authorities.is_empty() {
                    check_ambient_fact(unit, fact, authorities, findings);
                }
            }
        }
    }
}

fn check_ambient_fact(
    unit: &Unit,
    fact: &SourceFact,
    authorities: &[AmbientAuthority],
    findings: &mut Vec<Finding>,
) {
    for auth in authorities {
        if auth.granted.iter().any(|g| g == &unit.name) {
            continue;
        }
        let matched = match fact.kind {
            FactKind::AmbientImport => {
                auth.imports.iter().any(|imp| imp == &fact.detail)
                    || auth.paths.iter().any(|p| p == &fact.detail)
            }
            FactKind::AmbientRef => {
                auth.globals.iter().any(|g| g == &fact.detail)
                    || auth.paths.iter().any(|p| p == &fact.detail)
                    || auth.types.iter().any(|t| t == &fact.detail)
            }
            FactKind::HostImport
            | FactKind::HostGlobal
            | FactKind::UnsafeEscape
            | FactKind::ConsoleOutput
            | FactKind::AsyncConstruct
            | FactKind::InlineTest
            | FactKind::LintSuppression
            | FactKind::Deprecation => false,
        };
        if matched {
            findings.push(Finding {
                rule: RuleId::F5_3,
                path: fact.path.clone(),
                line: Some(fact.line),
                message: format!(
                    "Ambient authority \"{}\" (`{}`) is not granted to \"{}\" in `foundations/ambient.toml`.",
                    auth.name, fact.detail, unit.name
                ),
            });
        }
    }
}

fn check_unit_ambient_config(
    unit: &Unit,
    role: Role,
    authorities: &[AmbientAuthority],
    findings: &mut Vec<Finding>,
) {
    if authorities.is_empty() || !role.is_ambient_scoped() {
        return;
    }

    match unit.language {
        Language::Rust => {
            if !unit.is_tier0_file_unit
                && let Some(clippy_path) = &unit.clippy_toml_path
            {
                let expected = render_rust_ambient(&unit.name, authorities);
                let actual = unit.clippy_toml_content.as_deref().unwrap_or("");
                if !actual.contains(&expected) {
                    findings.push(Finding {
                        rule: RuleId::F5_3,
                        path: clippy_path.clone(),
                        line: None,
                        message: String::from(
                            "Run `arch-check ambient` to sync ambient-authority disallow lists in `clippy.toml`.",
                        ),
                    });
                }
            }
        }
        Language::Blood => {
            for cap in &unit.caps {
                for auth in authorities {
                    if auth.cap.as_deref() == Some(cap.as_str())
                        && !auth.granted.iter().any(|g| g == &unit.name)
                    {
                        findings.push(Finding {
                            rule: RuleId::F5_3,
                            path: unit.manifest_path.clone(),
                            line: None,
                            message: format!(
                                "Blood capability `{cap}` (authority \"{}\") is not granted to \"{}\" in `foundations/ambient.toml`.",
                                auth.name, unit.name
                            ),
                        });
                    }
                }
            }
        }
        Language::TypeScript | Language::Custom(_) => {}
    }
}
