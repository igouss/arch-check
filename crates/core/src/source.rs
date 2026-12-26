use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ir::{FactKind, Language, RepoSnapshot, Role, SourceFact, Unit};
use crate::rules::{Finding, Lint, LintLevel};

fn push_unscoped_test_io_finding(fact: &SourceFact, findings: &mut Vec<Finding>) {
    findings.push(Finding {
        lint: Lint::UnscopedTestIo,
        level: LintLevel::Deny,
        path: fact.path.clone(),
        line: Some(fact.line),
        message: format!(
            "Tests may only read `fixtures/`, `resources/`, or isolated scratch dirs, only write non-source data inside isolated scratch dirs, and must not generate source/manifest files (`{}`); use fixed fixtures and public APIs.",
            fact.detail
        ),
    });
}

fn push_test_spawns_process_finding(fact: &SourceFact, findings: &mut Vec<Finding>) {
    findings.push(Finding {
        lint: Lint::TestSpawnsProcess,
        level: LintLevel::Deny,
        path: fact.path.clone(),
        line: Some(fact.line),
        message: format!(
            "Tests must exercise the public API in-process instead of spawning subprocesses or shelling out to CLIs (`{}`).",
            fact.detail
        ),
    });
}

pub fn check_sources(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    for unit in &repo.units {
        let Some(role) = unit.role else {
            continue;
        };

        check_unit_purity_and_surface(unit, role, findings);
        check_unit_facts(unit, role, findings);
    }

    for fact in &repo.test_facts {
        match fact.kind {
            FactKind::UnscopedTestIo => push_unscoped_test_io_finding(fact, findings),
            FactKind::TestSpawnsProcess => push_test_spawns_process_finding(fact, findings),
            FactKind::HostImport
            | FactKind::HostGlobal
            | FactKind::UnsafeEscape
            | FactKind::ConsoleOutput
            | FactKind::AsyncConstruct
            | FactKind::InlineTest
            | FactKind::LintSuppression
            | FactKind::Deprecation => {}
        }
    }
}

fn check_unit_purity_and_surface(unit: &Unit, role: Role, findings: &mut Vec<Finding>) {
    if role.is_pure_core()
        && unit.language == Language::Rust
        && !unit.is_tier0_file_unit
        && unit.require_no_std
        && let Some(has_no_std) = unit.has_no_std
        && (!has_no_std || unit.has_extern_std)
    {
        let path = unit
            .lib_path
            .clone()
            .unwrap_or_else(|| unit.manifest_path.clone());
        findings.push(Finding {
            lint: Lint::ImpureCore,
            level: LintLevel::Deny,
            path,
            line: None,
            message: String::from("Declare `#![no_std]` and remove any `extern crate std`."),
        });
    }

    if matches!(role, Role::Domain | Role::Kit) {
        for test_file in &unit.src_test_files {
            findings.push(Finding {
                lint: Lint::InlineCoreTests,
                level: LintLevel::Deny,
                path: test_file.clone(),
                line: None,
                message: String::from(
                    "Move domain/kit tests out of `src/` into the unit's `tests/` directory.",
                ),
            });
        }
    }
}

fn has_ffi_exemption(unit: &Unit, role: Role) -> bool {
    !role.is_pure_core()
        && unit
            .ffi_adr
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty())
}

fn check_unit_facts(unit: &Unit, role: Role, findings: &mut Vec<Finding>) {
    let ffi_exempt = has_ffi_exemption(unit, role);
    for fact in &unit.facts {
        match fact.kind {
            FactKind::HostImport => {
                if role.is_pure_core() {
                    findings.push(Finding {
                        lint: Lint::ImpureCore,
                        level: LintLevel::Deny,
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
                        lint: Lint::ImpureCore,
                        level: LintLevel::Deny,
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
                if !ffi_exempt {
                    findings.push(Finding {
                        lint: Lint::UnsafeEscape,
                        level: LintLevel::Deny,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove unsafe or unsound escape `{}`; replace with a safe concrete type or isolate FFI in a non-core unit declaring `ffi_adr`.",
                            fact.detail
                        ),
                    });
                }
            }
            FactKind::ConsoleOutput => {
                if role.is_core_no_console() {
                    findings.push(Finding {
                        lint: Lint::ConsoleOutputInCore,
                        level: LintLevel::Deny,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Remove console/stdio output `{}` from {}; emit telemetry in entry.",
                            fact.detail,
                            role.as_str()
                        ),
                    });
                }
            }
            FactKind::AsyncConstruct => {
                if role == Role::Domain {
                    findings.push(Finding {
                        lint: Lint::AsyncInDomain,
                        level: LintLevel::Deny,
                        path: fact.path.clone(),
                        line: Some(fact.line),
                        message: format!(
                            "Keep domain synchronous (found `{}`); move async effects to app/entry.",
                            fact.detail
                        ),
                    });
                }
            }
            FactKind::InlineTest => {
                if matches!(role, Role::Domain | Role::Kit) {
                    findings.push(Finding {
                        lint: Lint::InlineCoreTests,
                        level: LintLevel::Deny,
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
                        lint: Lint::SilentLintSuppression,
                        level: LintLevel::Deny,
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
                findings.push(Finding {
                    lint: Lint::CompatShim,
                    level: LintLevel::Deny,
                    path: fact.path.clone(),
                    line: Some(fact.line),
                    message: String::from(
                        "Refactor all callers and delete obsolete symbols instead of leaving deprecation/compat shims.",
                    ),
                });
            }
            FactKind::UnscopedTestIo => push_unscoped_test_io_finding(fact, findings),
            FactKind::TestSpawnsProcess => push_test_spawns_process_finding(fact, findings),
        }
    }
}
