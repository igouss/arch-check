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
    InvalidArchMetadata,
    UncheckedScope,
    InlineCoreTests,
    ForbiddenWorkspaceDep,
    UnlistedDomainDep,
    StaleDomainDep,
    ExternalPathDep,
    CyclicDependency,
    TestDepInProd,
}

impl Lint {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingUnitMetadata => "missing_unit_metadata",
            Self::InvalidArchMetadata => "invalid_arch_metadata",
            Self::UncheckedScope => "unchecked_scope",
            Self::InlineCoreTests => "inline_core_tests",
            Self::ForbiddenWorkspaceDep => "forbidden_workspace_dep",
            Self::UnlistedDomainDep => "unlisted_domain_dep",
            Self::StaleDomainDep => "stale_domain_dep",
            Self::ExternalPathDep => "external_path_dep",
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
            "invalid_arch_metadata" => Some(Self::InvalidArchMetadata),
            "unchecked_scope" => Some(Self::UncheckedScope),
            "inline_core_tests" => Some(Self::InlineCoreTests),
            "forbidden_workspace_dep" => Some(Self::ForbiddenWorkspaceDep),
            "unlisted_domain_dep" => Some(Self::UnlistedDomainDep),
            "stale_domain_dep" => Some(Self::StaleDomainDep),
            "external_path_dep" => Some(Self::ExternalPathDep),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningMode {
    #[default]
    Default,
    Deny,
    Allow,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LintConfig {
    pub overrides: BTreeMap<Lint, LintLevel>,
    pub warnings: WarningMode,
}

impl LintConfig {
    pub fn apply(&mut self, target: &str, level: LintLevel) -> Result<(), String> {
        let norm = target.trim().strip_prefix("arch::").unwrap_or(target.trim());
        if norm == "warnings" {
            self.warnings = match level {
                LintLevel::Deny => WarningMode::Deny,
                LintLevel::Allow => WarningMode::Allow,
                LintLevel::Warn => WarningMode::Default,
            };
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
        match (base, self.warnings) {
            (LintLevel::Warn, WarningMode::Deny) => LintLevel::Deny,
            (LintLevel::Warn, WarningMode::Allow) => LintLevel::Allow,
            (LintLevel::Warn, WarningMode::Default) => LintLevel::Warn,
            (LintLevel::Allow, WarningMode::Default | WarningMode::Deny | WarningMode::Allow) => {
                LintLevel::Allow
            }
            (LintLevel::Deny, WarningMode::Default | WarningMode::Deny | WarningMode::Allow) => {
                LintLevel::Deny
            }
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

const INVALID_ARCH_METADATA: LintInfo = LintInfo {
    lint: Lint::InvalidArchMetadata,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Architecture manifests and Tier-0 file declarations are valid, current, and complete",
    why: "Malformed configs, stale unknown fields, deleted file entries, or unclassified source files silently weaken architecture boundaries.",
    how_to_fix: "Fix parse errors, remove stale fields from `foundations/arch.toml` / `[package.metadata.arch]` / `package.json#arch`, and ensure Tier-0 `files` match actual source files.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const UNCHECKED_SCOPE: LintInfo = LintInfo {
    lint: Lint::UncheckedScope,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Compiler and workspace scopes cannot silently check zero files or skip members",
    why: "A `tsconfig.json` extending a base config without `include`/`files`, dead glob patterns, or a mixed Cargo root workspace without complete `default-members` produces false-green checks.",
    how_to_fix: "Set explicit non-empty `include`/`files` matching real source files in `tsconfig.json`, and list all members in `workspace.default-members` for mixed root+workspace `Cargo.toml`.",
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

const STALE_DOMAIN_DEP: LintInfo = LintInfo {
    lint: Lint::StaleDomainDep,
    group: LintGroup::Dependencies,
    default_level: LintLevel::Deny,
    summary: "Every entry in `foundations/domain-deps.txt` is actively used by a pure-core unit",
    why: "Stale allow-list entries silently re-authorize removed dependencies if reintroduced later.",
    how_to_fix: "Remove unused entries from `foundations/domain-deps.txt`.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const EXTERNAL_PATH_DEP: LintInfo = LintInfo {
    lint: Lint::ExternalPathDep,
    group: LintGroup::Dependencies,
    default_level: LintLevel::Deny,
    summary: "Local path dependencies stay strictly inside the repository root",
    why: "Out-of-tree `path = \"../...\"` or `file:../...` dependencies break standalone installs, CI, and isolated sandboxes.",
    how_to_fix: "Replace out-of-tree path dependencies with published registry or git dependencies.",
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
    INVALID_ARCH_METADATA,
    UNCHECKED_SCOPE,
    INLINE_CORE_TESTS,
    FORBIDDEN_WORKSPACE_DEP,
    UNLISTED_DOMAIN_DEP,
    STALE_DOMAIN_DEP,
    EXTERNAL_PATH_DEP,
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
        Lint::InvalidArchMetadata => &INVALID_ARCH_METADATA,
        Lint::UncheckedScope => &UNCHECKED_SCOPE,
        Lint::InlineCoreTests => &INLINE_CORE_TESTS,
        Lint::ForbiddenWorkspaceDep => &FORBIDDEN_WORKSPACE_DEP,
        Lint::UnlistedDomainDep => &UNLISTED_DOMAIN_DEP,
        Lint::StaleDomainDep => &STALE_DOMAIN_DEP,
        Lint::ExternalPathDep => &EXTERNAL_PATH_DEP,
        Lint::CyclicDependency => &CYCLIC_DEPENDENCY,
        Lint::TestDepInProd => &TEST_DEP_IN_PROD,
    }
}
