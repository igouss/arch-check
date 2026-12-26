use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use core::fmt;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintGroup {
    Purity,
    Safety,
    Structure,
    Hygiene,
    Dependencies,
}

impl LintGroup {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Purity => "purity",
            Self::Safety => "safety",
            Self::Structure => "structure",
            Self::Hygiene => "hygiene",
            Self::Dependencies => "dependencies",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().strip_prefix("arch::").unwrap_or(raw.trim());
        match norm {
            "purity" => Some(Self::Purity),
            "safety" => Some(Self::Safety),
            "structure" => Some(Self::Structure),
            "hygiene" => Some(Self::Hygiene),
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
    ImpureCore,
    UnsafeEscape,
    MissingUnitMetadata,
    ConsoleOutputInCore,
    AsyncInDomain,
    InlineCoreTests,
    SilentLintSuppression,
    CompatShim,
    ForbiddenWorkspaceDep,
    UnlistedDomainDep,
    CyclicDependency,
    TestDepInProd,
    UnscopedTestIo,
    TestSpawnsProcess,
}

impl Lint {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ImpureCore => "impure_core",
            Self::UnsafeEscape => "unsafe_escape",
            Self::MissingUnitMetadata => "missing_unit_metadata",
            Self::ConsoleOutputInCore => "console_output_in_core",
            Self::AsyncInDomain => "async_in_domain",
            Self::InlineCoreTests => "inline_core_tests",
            Self::SilentLintSuppression => "silent_lint_suppression",
            Self::CompatShim => "compat_shim",
            Self::ForbiddenWorkspaceDep => "forbidden_workspace_dep",
            Self::UnlistedDomainDep => "unlisted_domain_dep",
            Self::CyclicDependency => "cyclic_dependency",
            Self::TestDepInProd => "test_dep_in_prod",
            Self::UnscopedTestIo => "unscoped_test_io",
            Self::TestSpawnsProcess => "test_spawns_process",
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
            "impure_core" => Some(Self::ImpureCore),
            "unsafe_escape" => Some(Self::UnsafeEscape),
            "missing_unit_metadata" => Some(Self::MissingUnitMetadata),
            "console_output_in_core" => Some(Self::ConsoleOutputInCore),
            "async_in_domain" => Some(Self::AsyncInDomain),
            "inline_core_tests" => Some(Self::InlineCoreTests),
            "silent_lint_suppression" => Some(Self::SilentLintSuppression),
            "compat_shim" => Some(Self::CompatShim),
            "forbidden_workspace_dep" => Some(Self::ForbiddenWorkspaceDep),
            "unlisted_domain_dep" => Some(Self::UnlistedDomainDep),
            "cyclic_dependency" => Some(Self::CyclicDependency),
            "test_dep_in_prod" => Some(Self::TestDepInProd),
            "unscoped_test_io" => Some(Self::UnscopedTestIo),
            "test_spawns_process" => Some(Self::TestSpawnsProcess),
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
    Ast,
    AstAndCompiler,
    GraphAndAst,
}

impl Enforcement {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Graph => "graph",
            Self::Ast => "ast",
            Self::AstAndCompiler => "ast+compiler",
            Self::GraphAndAst => "graph+ast",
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

const IMPURE_CORE: LintInfo = LintInfo {
    lint: Lint::ImpureCore,
    group: LintGroup::Purity,
    default_level: LintLevel::Deny,
    summary: "Pure hostless domain/api/kit core (no host imports, host globals, or std)",
    why: "Host I/O, clocks, randomness, and OS bindings in core logic break determinism, offline testing, and portability.",
    how_to_fix: "Move I/O behind an interface in `app`/`entry` and keep Rust core `#![no_std]`.",
    rust: Enforcement::AstAndCompiler,
    typescript: Enforcement::Ast,
};

const UNSAFE_ESCAPE: LintInfo = LintInfo {
    lint: Lint::UnsafeEscape,
    group: LintGroup::Safety,
    default_level: LintLevel::Deny,
    summary: "No unsafe or unsound type escapes (`unsafe`, `any`) outside exempted non-core units",
    why: "Unsafe blocks and `any` undermine memory/type safety unless confined to a dedicated boundary unit.",
    how_to_fix: "Replace with safe concrete types, or isolate unavoidable FFI in a non-core unit declaring `ffi_adr`.",
    rust: Enforcement::AstAndCompiler,
    typescript: Enforcement::AstAndCompiler,
};

const MISSING_UNIT_METADATA: LintInfo = LintInfo {
    lint: Lint::MissingUnitMetadata,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Explicit unit role metadata and required language toolchain configuration",
    why: "Unclassified units bypass dependency-direction and purity checks silently.",
    how_to_fix: "Declare a valid `role` in Cargo.toml, package.json, or `foundations/arch.toml`, plus required lint/tsconfig files.",
    rust: Enforcement::Graph,
    typescript: Enforcement::Graph,
};

const CONSOLE_OUTPUT_IN_CORE: LintInfo = LintInfo {
    lint: Lint::ConsoleOutputInCore,
    group: LintGroup::Purity,
    default_level: LintLevel::Deny,
    summary: "No stdout/stderr/console output in domain/api/kit/app",
    why: "Direct stdio writes create hidden side effects and pollute library/service output streams.",
    how_to_fix: "Return structured values/events and emit telemetry or logs in `entry`.",
    rust: Enforcement::AstAndCompiler,
    typescript: Enforcement::AstAndCompiler,
};

const ASYNC_IN_DOMAIN: LintInfo = LintInfo {
    lint: Lint::AsyncInDomain,
    group: LintGroup::Purity,
    default_level: LintLevel::Deny,
    summary: "Domain stays synchronous (no async/await/Promise)",
    why: "Synchronous state transitions remain deterministic, fast to test, and free of runtime scheduling hazards.",
    how_to_fix: "Keep domain decisions synchronous and orchestrate async I/O in `app` or `entry`.",
    rust: Enforcement::Ast,
    typescript: Enforcement::Ast,
};

const INLINE_CORE_TESTS: LintInfo = LintInfo {
    lint: Lint::InlineCoreTests,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Domain/kit tests live outside `src/` (in external `tests/`)",
    why: "External tests exercise only the public API boundary, keeping internal refactors free of test breakage.",
    how_to_fix: "Move unit/behavior tests out of `src/` into the unit's `tests/` directory.",
    rust: Enforcement::GraphAndAst,
    typescript: Enforcement::Graph,
};

const SILENT_LINT_SUPPRESSION: LintInfo = LintInfo {
    lint: Lint::SilentLintSuppression,
    group: LintGroup::Hygiene,
    default_level: LintLevel::Deny,
    summary: "No silent lint or type suppressions in domain/api/kit `src/`",
    why: "Inline suppressions (`#[allow(...)]`, `@ts-ignore`, `biome-ignore`) hide defects and erode mechanical guarantees.",
    how_to_fix: "Fix the underlying code issue or deliberately relax the rule in project configuration.",
    rust: Enforcement::Ast,
    typescript: Enforcement::Ast,
};

const COMPAT_SHIM: LintInfo = LintInfo {
    lint: Lint::CompatShim,
    group: LintGroup::Hygiene,
    default_level: LintLevel::Deny,
    summary: "No deprecation or backward-compatibility shims (`#[deprecated]`, `@deprecated`, `TODO(compat)`)",
    why: "Leaving dead compatibility aliases accumulates stale paths that confuse both humans and agents.",
    how_to_fix: "Refactor callers directly and delete obsolete symbols.",
    rust: Enforcement::Ast,
    typescript: Enforcement::Ast,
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
    summary: "Workspace and Tier-0 dependency graph is strictly acyclic",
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

const UNSCOPED_TEST_IO: LintInfo = LintInfo {
    lint: Lint::UnscopedTestIo,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Tests only read fixtures/resources/scratch and only write non-source data in isolated scratch dirs",
    why: "Reading committed source files couples tests to file layout, writing outside isolated scratch dirs mutates the repo, and generating source/manifest code inline duplicates fixtures.",
    how_to_fix: "Keep test inputs as fixed files in `fixtures/` or `resources/`, restrict runtime data writes to isolated temp/scratch dirs, and test observable behavior through the public API.",
    rust: Enforcement::Ast,
    typescript: Enforcement::Ast,
};

const TEST_SPAWNS_PROCESS: LintInfo = LintInfo {
    lint: Lint::TestSpawnsProcess,
    group: LintGroup::Structure,
    default_level: LintLevel::Deny,
    summary: "Tests exercise the public API in-process instead of spawning subprocesses or shelling out to CLIs",
    why: "Spawning binaries or shell commands in tests bypasses the typed public API, couples verification to CLI flags and stdio text, and slows feedback.",
    how_to_fix: "Expose a small public API and test behavior in-process; if a dedicated E2E suite must spawn a daemon or binary, opt out explicitly in `foundations/arch.toml`.",
    rust: Enforcement::Ast,
    typescript: Enforcement::Ast,
};

const CATALOG: &[LintInfo] = &[
    IMPURE_CORE,
    UNSAFE_ESCAPE,
    MISSING_UNIT_METADATA,
    CONSOLE_OUTPUT_IN_CORE,
    ASYNC_IN_DOMAIN,
    INLINE_CORE_TESTS,
    SILENT_LINT_SUPPRESSION,
    COMPAT_SHIM,
    FORBIDDEN_WORKSPACE_DEP,
    UNLISTED_DOMAIN_DEP,
    CYCLIC_DEPENDENCY,
    TEST_DEP_IN_PROD,
    UNSCOPED_TEST_IO,
    TEST_SPAWNS_PROCESS,
];

#[must_use]
pub const fn lint_catalog() -> &'static [LintInfo] {
    CATALOG
}

#[must_use]
pub const fn lint_info(lint: Lint) -> &'static LintInfo {
    match lint {
        Lint::ImpureCore => &IMPURE_CORE,
        Lint::UnsafeEscape => &UNSAFE_ESCAPE,
        Lint::MissingUnitMetadata => &MISSING_UNIT_METADATA,
        Lint::ConsoleOutputInCore => &CONSOLE_OUTPUT_IN_CORE,
        Lint::AsyncInDomain => &ASYNC_IN_DOMAIN,
        Lint::InlineCoreTests => &INLINE_CORE_TESTS,
        Lint::SilentLintSuppression => &SILENT_LINT_SUPPRESSION,
        Lint::CompatShim => &COMPAT_SHIM,
        Lint::ForbiddenWorkspaceDep => &FORBIDDEN_WORKSPACE_DEP,
        Lint::UnlistedDomainDep => &UNLISTED_DOMAIN_DEP,
        Lint::CyclicDependency => &CYCLIC_DEPENDENCY,
        Lint::TestDepInProd => &TEST_DEP_IN_PROD,
        Lint::UnscopedTestIo => &UNSCOPED_TEST_IO,
        Lint::TestSpawnsProcess => &TEST_SPAWNS_PROCESS,
    }
}
