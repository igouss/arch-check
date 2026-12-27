use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ir::{Language, RepoSnapshot, Role, Unit, UnitKind};
use crate::rules::{Finding, Lint, LintLevel};

pub fn check_graph(repo: &RepoSnapshot, findings: &mut Vec<Finding>) {
    for issue in &repo.metadata_issues {
        findings.push(Finding {
            lint: Lint::InvalidArchMetadata,
            level: LintLevel::Deny,
            path: issue.path.clone(),
            line: None,
            message: issue.message.clone(),
        });
    }

    for issue in &repo.scope_issues {
        findings.push(Finding {
            lint: Lint::UncheckedScope,
            level: LintLevel::Deny,
            path: issue.path.clone(),
            line: None,
            message: issue.message.clone(),
        });
    }

    for dep in &repo.external_path_deps {
        findings.push(Finding {
            lint: Lint::ExternalPathDep,
            level: LintLevel::Deny,
            path: dep.manifest_path.clone(),
            line: None,
            message: format!(
                "Replace out-of-tree path dependency \"{}\" (`{}`) with a published or git dependency.",
                dep.dep_name, dep.raw_path
            ),
        });
    }

    let mut by_name: BTreeMap<&str, &Unit> = BTreeMap::new();
    for unit in &repo.units {
        if let Some(prev) = by_name.insert(unit.name.as_str(), unit) {
            findings.push(Finding {
                lint: Lint::InvalidArchMetadata,
                level: LintLevel::Deny,
                path: unit.manifest_path.clone(),
                line: None,
                message: format!(
                    "Duplicate unit name \"{}\" (already declared in `{}`).",
                    unit.name, prev.manifest_path
                ),
            });
        }
    }

    let domain_allow: BTreeSet<&str> = repo.domain_deps_allow.iter().map(String::as_str).collect();
    let mut used_domain_deps: BTreeSet<&str> = BTreeSet::new();

    for unit in &repo.units {
        check_unit_metadata(unit, findings);
        let Some(role) = unit.role else {
            continue;
        };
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
        check_unit_deps(
            unit,
            role,
            &by_name,
            &domain_allow,
            &mut used_domain_deps,
            findings,
        );
    }

    for allowed in &repo.domain_deps_allow {
        if !used_domain_deps.contains(allowed.as_str()) {
            findings.push(Finding {
                lint: Lint::StaleDomainDep,
                level: LintLevel::Deny,
                path: String::from("foundations/domain-deps.txt"),
                line: None,
                message: format!(
                    "Remove unused allow-list entry \"{allowed}\" from `foundations/domain-deps.txt`."
                ),
            });
        }
    }

    check_cycles(&repo.units, &by_name, findings);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Visiting,
    Done,
}

fn dfs_cycle<'a>(
    node: &'a str,
    by_name: &BTreeMap<&'a str, &'a Unit>,
    state: &mut BTreeMap<&'a str, VisitState>,
    stack: &mut Vec<&'a str>,
    reported: &mut BTreeSet<String>,
    findings: &mut Vec<Finding>,
) {
    state.insert(node, VisitState::Visiting);
    stack.push(node);

    if let Some(unit) = by_name.get(node) {
        for dep in &unit.prod_deps {
            let Some(target) = by_name.get(dep.as_str()) else {
                continue;
            };
            match state.get(target.name.as_str()).copied() {
                Some(VisitState::Visiting) => {
                    let start = stack
                        .iter()
                        .position(|&n| n == target.name.as_str())
                        .unwrap_or(0);
                    let mut cycle_nodes: Vec<&str> = stack.get(start..).unwrap_or(&[]).to_vec();
                    cycle_nodes.push(target.name.as_str());
                    let key = cycle_nodes.join(" -> ");
                    if reported.insert(key.clone()) {
                        findings.push(Finding {
                            lint: Lint::CyclicDependency,
                            level: LintLevel::Deny,
                            path: unit.manifest_path.clone(),
                            line: None,
                            message: format!(
                                "Break dependency cycle `{key}` so the unit graph remains acyclic."
                            ),
                        });
                    }
                }
                Some(VisitState::Done) => {}
                None => dfs_cycle(
                    target.name.as_str(),
                    by_name,
                    state,
                    stack,
                    reported,
                    findings,
                ),
            }
        }
    }

    stack.pop();
    state.insert(node, VisitState::Done);
}

fn check_cycles(units: &[Unit], by_name: &BTreeMap<&str, &Unit>, findings: &mut Vec<Finding>) {
    let mut state: BTreeMap<&str, VisitState> = BTreeMap::new();
    let mut stack: Vec<&str> = Vec::new();
    let mut reported: BTreeSet<String> = BTreeSet::new();
    for unit in units {
        if !state.contains_key(unit.name.as_str()) {
            dfs_cycle(
                unit.name.as_str(),
                by_name,
                &mut state,
                &mut stack,
                &mut reported,
                findings,
            );
        }
    }
}

fn check_unit_metadata(unit: &Unit, findings: &mut Vec<Finding>) {
    if unit.role.is_none() {
        let fix = match unit.kind.language() {
            Language::Rust => {
                "Declare a valid `role` under `[package.metadata.arch]` in Cargo.toml."
            }
            Language::TypeScript => {
                "Declare a valid `\"arch\": { \"role\": \"<role>\" }` in package.json."
            }
        };
        findings.push(Finding {
            lint: Lint::MissingUnitMetadata,
            level: LintLevel::Deny,
            path: unit.manifest_path.clone(),
            line: None,
            message: String::from(fix),
        });
    }

    match unit.kind {
        UnitKind::Tier0File { .. } => {}
        UnitKind::RustCrate {
            has_workspace_lints: false,
        } => {
            findings.push(Finding {
                lint: Lint::MissingUnitMetadata,
                level: LintLevel::Deny,
                path: unit.manifest_path.clone(),
                line: None,
                message: String::from("Add `[lints] workspace = true` to inherit workspace lints."),
            });
        }
        UnitKind::RustCrate {
            has_workspace_lints: true,
        } => {}
        UnitKind::TypeScriptPackage {
            has_tsconfig: false,
        } => {
            findings.push(Finding {
                lint: Lint::MissingUnitMetadata,
                level: LintLevel::Deny,
                path: unit.manifest_path.clone(),
                line: None,
                message: String::from(
                    "Add a package-level `tsconfig.json` extending `tsconfig.base.json`.",
                ),
            });
        }
        UnitKind::TypeScriptPackage { has_tsconfig: true } => {}
    }
}

fn check_unit_deps<'a>(
    unit: &'a Unit,
    role: Role,
    by_name: &BTreeMap<&'a str, &'a Unit>,
    domain_allow: &BTreeSet<&str>,
    used_domain_deps: &mut BTreeSet<&'a str>,
    findings: &mut Vec<Finding>,
) {
    for dep_name in &unit.prod_deps {
        if let Some(dep_unit) = by_name.get(dep_name.as_str()) {
            if let Some(dep_role) = dep_unit.role {
                if dep_role.is_testing() && role != Role::Test {
                    findings.push(Finding {
                        lint: Lint::TestDepInProd,
                        level: LintLevel::Deny,
                        path: unit.manifest_path.clone(),
                        line: None,
                        message: format!(
                            "Move testing dependency \"{dep_name}\" from production dependencies to dev-dependencies."
                        ),
                    });
                }
                if role == Role::Domain
                    && dep_role == Role::Domain
                    && dep_unit.context != unit.context
                {
                    findings.push(Finding {
                        lint: Lint::ForbiddenWorkspaceDep,
                        level: LintLevel::Deny,
                        path: unit.manifest_path.clone(),
                        line: None,
                        message: format!(
                            "Do not depend on another context's domain \"{dep_name}\"; depend on its api instead."
                        ),
                    });
                } else if !role.allows_workspace_dep(dep_role) {
                    findings.push(Finding {
                        lint: Lint::ForbiddenWorkspaceDep,
                        level: LintLevel::Deny,
                        path: unit.manifest_path.clone(),
                        line: None,
                        message: format!(
                            "Remove forbidden workspace dependency \"{dep_name}\" (role \"{}\") from \"{}\".",
                            dep_role.as_str(),
                            role.as_str()
                        ),
                    });
                }
            }
        } else if role.is_pure_core() {
            used_domain_deps.insert(dep_name.as_str());
            if !domain_allow.contains(dep_name.as_str()) {
                findings.push(Finding {
                    lint: Lint::UnlistedDomainDep,
                    level: LintLevel::Deny,
                    path: unit.manifest_path.clone(),
                    line: None,
                    message: format!(
                        "Remove external dependency \"{dep_name}\" from {} or allow-list it in `foundations/domain-deps.txt`.",
                        role.as_str()
                    ),
                });
            }
        }
    }
}
