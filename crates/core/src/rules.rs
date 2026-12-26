use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use core::fmt;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintGroup {
    Structure,
    Dependencies,
}

impl LintGroup {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Dependencies => "dependencies",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().strip_prefix("arch::").unwrap_or(raw.trim());
        match norm {
            "structure" => Some(Self::Structure),
            "dependencies" => Some(Self::Dependencies),
            _ => None,
        }
    }
}

impl fmt::Display for LintGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintLevel {
    Allow,
    Warn,
    Deny,
}

impl LintLevel {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Warn => "warn",
            Self::Deny => "deny",
        }
    }

    #[must_use]
    pub const fn diagnostic_label(self) -> &'static str {
        match self {
            Self::Allow => "note",
            Self::Warn => "warning",
            Self::Deny => "error",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "allow" => Some(Self::Allow),
            "warn" | "warning" => Some(Self::Warn),
            "deny" | "error" => Some(Self::Deny),
            _ => None,
        }
    }
}

impl fmt::Display for LintLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lint {
    MissingUnitMetadata,
    InlineCoreTests,
    ForbiddenWorkspaceDep,
    UnlistedDomainDep,
    CyclicDependency,
    TestDepInProd,
}

impl Lint {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingUnitMetadata => "missing_unit_metadata",
            Self::InlineCoreTests => "inline_core_tests",
            Self::ForbiddenWorkspaceDep => "forbidden_workspace_dep",
            Self::UnlistedDomainDep => "unlisted_domain_dep",
            Self::CyclicDependency => "cyclic_dependency",
            Self::TestDepInProd => "test_dep_in_prod",
        }
    }

    #[must_use]
    pub const fn group(self) -> LintGroup {
        lint_info(self).group
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().strip_prefix("arch::").unwrap_or(raw.trim());
        match norm {
            "missing_unit_metadata" => Some(Self::MissingUnitMetadata),
            "inline_core_tests" => Some(Self::InlineCoreTests),
            "forbidden_workspace_dep" => Some(Self::ForbiddenWorkspaceDep),
            "unlisted_domain_dep" => Some(Self::UnlistedDomainDep),
            "cyclic_dependency" => Some(Self::CyclicDependency),
            "test_dep_in_prod" => Some(Self::TestDepInProd),
            _ => None,
        }
    }
}

impl fmt::Display for Lint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LintConfig {
    pub overrides: BTreeMap<Lint, LintLevel>,
    pub deny_warnings: bool,
    pub allow_warnings: bool,
}

impl LintConfig {
    pub fn apply(&mut self, target: &str, level: LintLevel) -> Result<(), String> {
        let norm = target.trim().strip_prefix("arch::").unwrap_or(target.trim());
        if norm == "warnings" {
            match level {
                LintLevel::Deny => {
                    self.deny_warnings = true;
                    self.allow_warnings = false;
                }
                LintLevel::Allow => {
                    self.allow_warnings = true;
                    self.deny_warnings = false;
                }
                LintLevel::Warn => {
                    self.deny_warnings = false;
                    self.allow_warnings = false;
                }
            }
            return Ok(());
        }
        if norm == "all" {
            for info in lint_catalog() {
                self.overrides.insert(info.lint, level);
            }
            return Ok(());
        }
        if let Some(group) = LintGroup::parse(norm) {
            for info in lint_catalog() {
                if info.group == group {
                    self.overrides.insert(info.lint, level);
                }
            }
            return Ok(());
        }
        if let Some(lint) = Lint::parse(norm) {
            self.overrides.insert(lint, level);
            return Ok(());
        }
        Err(format!(
            "unknown lint or group `{target}` (run `arch-check list` to see available lints and groups)"
        ))
    }

    #[must_use]
    pub fn level_for(&self, lint: Lint) -> LintLevel {
        let base = self
            .overrides
            .get(&lint)
            .copied()
            .unwrap_or_else(|| lint_info(lint).default_level);
        match base {
            LintLevel::Warn if self.deny_warnings => LintLevel::Deny,
            LintLevel::Warn if self.allow_warnings => LintLevel::Allow,
            LintLevel::Warn => LintLevel::Warn,
            LintLevel::Allow => LintLevel::Allow,
            LintLevel::Deny => LintLevel::Deny,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Enforcement {
    Graph,
}

impl Enforcement {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Graph => "graph",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LintInfo {
    pub lint: Lint,
    pub group: LintGroup,
    pub default_level: LintLevel,
    pub summary: &'static str,
    pub why: &'static str,
    pub how_to_fix: &'static str,
    pub rust: Enforcement,
    pub typescript: Enforcement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub lint: Lint,
    pub level: LintLevel,
    pub path: String,
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = self.level.diagnostic_label();
        match self.line {
            Some(line) => write!(
                f,
                "{label}[arch::{}] {}:{}: {}",
                self.lint, self.path, line, self.message
            ),
            None => write!(
                f,
                "{label}[arch::{}] {}: {}",
                self.lint, self.path, self.message
            ),
        }
    }
}

const MISSING_UNIT_METADATA: LintInfo = LintInfo {
    lint: Lint::MissingUnitMetadata,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Explicit unit role metadata and required language toolchain configuration",
    why: "Unclassified units bypass dependency-direction and native static-analysis checks silently.",
    how_to_fix: "Declare a valid `role` in Cargo.toml, package.json, or `foundations/arch.toml`, plus required `[lints]` / `tsconfig.json` config.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const INLINE_CORE_TESTS: LintInfo = LintInfo {
    lint: Lint::InlineCoreTests,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Domain/kit test files live outside `src/` (in external `tests/`)",
    why: "External tests exercise only the public API boundary, keeping internal refactors free of test breakage.",
    how_to_fix: "Move test files out of `src/` into the unit's `tests/` directory.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const FORBIDDEN_WORKSPACE_DEP: LintInfo = LintInfo {
    lint: Lint::ForbiddenWorkspaceDep,
    group: LintGroup::Dependencies,
    default_level: LintLevel::Deny,
    summary: "Workspace dependencies obey the role matrix and cross-context isolation",
    why: "Inward dependency direction prevents domain logic from coupling to outer layers or peer domains.",
    how_to_fix: "Invert the dependency through an interface or depend on the peer context's `api` unit.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const UNLISTED_DOMAIN_DEP: LintInfo = LintInfo {
    lint: Lint::UnlistedDomainDep,
    group: LintGroup::Dependencies,
    default_level: LintLevel::Deny,
    summary: "External domain/api/kit dependencies are allow-listed in `foundations/domain-deps.txt`",
    why: "Unvetted third-party crates/packages in pure core pull in transitive host I/O and supply-chain risk.",
    how_to_fix: "Move the dependency to `app`/`entry`, or explicitly allow-list it in `foundations/domain-deps.txt`.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const CYCLIC_DEPENDENCY: LintInfo = LintInfo {
    lint: Lint::CyclicDependency,
    group: LintGroup::Dependencies,
    default_level: LintLevel::Deny,
    summary: "Workspace unit dependency graph is strictly acyclic",
    why: "Dependency cycles prevent independent compilation, layering, and clean extraction.",
    how_to_fix: "Extract shared types into `kit`/`api` or invert one edge.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const TEST_DEP_IN_PROD: LintInfo = LintInfo {
    lint: Lint::TestDepInProd,
    group: LintGroup::Dependencies,
    default_level: LintLevel::Deny,
    summary: "Testing units (`test`) stay in dev-dependencies",
    why: "Shipping test harnesses or fakes in production dependencies bloats binaries and risks test-only shortcuts in prod.",
    how_to_fix: "Move testing units from `dependencies` to `dev-dependencies`.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const CATALOG: &[LintInfo] = &[
    MISSING_UNIT_METADATA,
    INLINE_CORE_TESTS,
    FORBIDDEN_WORKSPACE_DEP,
    UNLISTED_DOMAIN_DEP,
    CYCLIC_DEPENDENCY,
    TEST_DEP_IN_PROD,
];

#[must_use]
pub const fn lint_catalog() -> &'static [LintInfo] {
    CATALOG
}

#[must_use]
pub const fn lint_info(lint: Lint) -> &'static LintInfo {
    match lint {
        Lint::MissingUnitMetadata => &MISSING_UNIT_METADATA,
        Lint::InlineCoreTests => &INLINE_CORE_TESTS,
        Lint::ForbiddenWorkspaceDep => &FORBIDDEN_WORKSPACE_DEP,
        Lint::UnlistedDomainDep => &UNLISTED_DOMAIN_DEP,
        Lint::CyclicDependency => &CYCLIC_DEPENDENCY,
        Lint::TestDepInProd => &TEST_DEP_IN_PROD,
    }
}
