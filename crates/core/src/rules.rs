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
    Boundaries,
    Dependencies,
    Authority,
}

impl LintGroup {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Purity => "purity",
            Self::Safety => "safety",
            Self::Structure => "structure",
            Self::Hygiene => "hygiene",
            Self::Boundaries => "boundaries",
            Self::Dependencies => "dependencies",
            Self::Authority => "authority",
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
            "boundaries" => Some(Self::Boundaries),
            "dependencies" => Some(Self::Dependencies),
            "authority" => Some(Self::Authority),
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
    ExcessivePublicApi,
    ForbiddenWorkspaceDep,
    UnlistedDomainDep,
    CyclicDependency,
    TestDepInProd,
    LeakedConfinedDep,
    MissingAdapterMetadata,
    CrossQuantumSyncCall,
    UngrantedAmbientAuthority,
    MissingNegativeFixture,
    TestReadsRepoFiles,
    ImplementationComment,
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
            Self::ExcessivePublicApi => "excessive_public_api",
            Self::ForbiddenWorkspaceDep => "forbidden_workspace_dep",
            Self::UnlistedDomainDep => "unlisted_domain_dep",
            Self::CyclicDependency => "cyclic_dependency",
            Self::TestDepInProd => "test_dep_in_prod",
            Self::LeakedConfinedDep => "leaked_confined_dep",
            Self::MissingAdapterMetadata => "missing_adapter_metadata",
            Self::CrossQuantumSyncCall => "cross_quantum_sync_call",
            Self::UngrantedAmbientAuthority => "ungranted_ambient_authority",
            Self::MissingNegativeFixture => "missing_negative_fixture",
            Self::TestReadsRepoFiles => "test_reads_repo_files",
            Self::ImplementationComment => "implementation_comment",
        }
    }

    #[must_use]
    pub const fn group(self) -> LintGroup {
        match self {
            Self::ImpureCore | Self::ConsoleOutputInCore | Self::AsyncInDomain => LintGroup::Purity,
            Self::UnsafeEscape => LintGroup::Safety,
            Self::MissingUnitMetadata | Self::InlineCoreTests | Self::TestReadsRepoFiles => {
                LintGroup::Structure
            }
            Self::SilentLintSuppression
            | Self::CompatShim
            | Self::MissingNegativeFixture
            | Self::ImplementationComment => LintGroup::Hygiene,
            Self::ExcessivePublicApi
            | Self::MissingAdapterMetadata
            | Self::CrossQuantumSyncCall => LintGroup::Boundaries,
            Self::ForbiddenWorkspaceDep
            | Self::UnlistedDomainDep
            | Self::CyclicDependency
            | Self::TestDepInProd
            | Self::LeakedConfinedDep => LintGroup::Dependencies,
            Self::UngrantedAmbientAuthority => LintGroup::Authority,
        }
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
            "excessive_public_api" => Some(Self::ExcessivePublicApi),
            "forbidden_workspace_dep" => Some(Self::ForbiddenWorkspaceDep),
            "unlisted_domain_dep" => Some(Self::UnlistedDomainDep),
            "cyclic_dependency" => Some(Self::CyclicDependency),
            "test_dep_in_prod" => Some(Self::TestDepInProd),
            "leaked_confined_dep" => Some(Self::LeakedConfinedDep),
            "missing_adapter_metadata" => Some(Self::MissingAdapterMetadata),
            "cross_quantum_sync_call" => Some(Self::CrossQuantumSyncCall),
            "ungranted_ambient_authority" => Some(Self::UngrantedAmbientAuthority),
            "missing_negative_fixture" => Some(Self::MissingNegativeFixture),
            "test_reads_repo_files" => Some(Self::TestReadsRepoFiles),
            "implementation_comment" => Some(Self::ImplementationComment),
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
    Universal,
    Graph,
    Ast,
    AstAndCompiler,
    GraphAndAst,
    GraphAndCompiler,
    Plugin,
}

impl Enforcement {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Universal => "universal",
            Self::Graph => "graph",
            Self::Ast => "ast",
            Self::AstAndCompiler => "ast+compiler",
            Self::GraphAndAst => "graph+ast",
            Self::GraphAndCompiler => "graph+compiler",
            Self::Plugin => "plugin",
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
    pub blood: Enforcement,
    pub generic: Enforcement,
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

const CATALOG: [LintInfo; 20] = [
    LintInfo {
        lint: Lint::ImpureCore,
        group: LintGroup::Purity,
        default_level: LintLevel::Deny,
        summary: "Pure hostless domain/api/kit core (no host imports, host globals, std, or non-empty caps)",
        why: "Host I/O, clocks, randomness, and OS bindings in core logic break determinism, offline testing, and portability.",
        how_to_fix: "Move I/O behind a port interface, keep Rust core `#![no_std]`, and keep Blood core `caps: []`.",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::Ast,
        blood: Enforcement::GraphAndAst,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::UnsafeEscape,
        group: LintGroup::Safety,
        default_level: LintLevel::Deny,
        summary: "No unsafe or unsound type escapes (`unsafe`, `any`, `ffi`) outside exempted non-core adapters",
        why: "Unsafe blocks, `any`, and raw FFI undermine memory/type safety unless confined to a dedicated boundary adapter.",
        how_to_fix: "Replace with safe concrete types, or isolate unavoidable FFI in a non-core adapter declaring `ffi_adr`.",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::AstAndCompiler,
        blood: Enforcement::AstAndCompiler,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::MissingUnitMetadata,
        group: LintGroup::Structure,
        default_level: LintLevel::Deny,
        summary: "Explicit unit role metadata and required language toolchain configuration",
        why: "Unclassified units bypass dependency-direction and purity checks silently.",
        how_to_fix: "Declare a valid `role` in Cargo.toml, package.json, or `foundations/arch.toml`, plus required lint/tsconfig files.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::ConsoleOutputInCore,
        group: LintGroup::Purity,
        default_level: LintLevel::Deny,
        summary: "No stdout/stderr/console output in domain/api/kit/ports/app",
        why: "Direct stdio writes create hidden side effects and pollute library/service output streams.",
        how_to_fix: "Return structured values/events and emit telemetry or logs in outer adapters/entry.",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::AstAndCompiler,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::AsyncInDomain,
        group: LintGroup::Purity,
        default_level: LintLevel::Deny,
        summary: "Domain stays synchronous (no async/await/Promise/spawn)",
        why: "Synchronous state transitions remain deterministic, fast to test, and free of runtime scheduling hazards.",
        how_to_fix: "Keep domain decisions synchronous and orchestrate async I/O in `ports` or `app`.",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::InlineCoreTests,
        group: LintGroup::Structure,
        default_level: LintLevel::Deny,
        summary: "Domain/kit tests live outside `src/` (in external `tests/`)",
        why: "External tests exercise only the public API boundary, keeping internal refactors free of test breakage.",
        how_to_fix: "Move unit/behavior tests out of `src/` into the unit's `tests/` directory.",
        rust: Enforcement::GraphAndAst,
        typescript: Enforcement::Graph,
        blood: Enforcement::GraphAndAst,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::SilentLintSuppression,
        group: LintGroup::Hygiene,
        default_level: LintLevel::Deny,
        summary: "No silent lint or type suppressions in domain/api/kit `src/`",
        why: "Inline suppressions (`#[allow(...)]`, `@ts-ignore`, `biome-ignore`) hide defects and erode mechanical guarantees.",
        how_to_fix: "Fix the underlying code issue or deliberately relax the rule in project configuration.",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::CompatShim,
        group: LintGroup::Hygiene,
        default_level: LintLevel::Deny,
        summary: "No deprecation or backward-compatibility shims (`#[deprecated]`, `@deprecated`, `TODO(compat)`)",
        why: "Leaving dead compatibility aliases accumulates stale paths that confuse both humans and agents.",
        how_to_fix: "Refactor callers directly and delete obsolete symbols.",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::ExcessivePublicApi,
        group: LintGroup::Boundaries,
        default_level: LintLevel::Deny,
        summary: "Public API surface stays within minimal export budget (`max_pub_items`, default 12)",
        why: "Narrow public boundaries reduce coupling and keep internals freely refactorable.",
        how_to_fix: "Reduce exported symbols to the minimal caller boundary, or raise `max_pub_items` explicitly if justified.",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::ForbiddenWorkspaceDep,
        group: LintGroup::Dependencies,
        default_level: LintLevel::Deny,
        summary: "Workspace dependencies obey the role matrix and cross-context isolation",
        why: "Inward dependency direction prevents domain logic from coupling to adapters, app shells, or peer domains.",
        how_to_fix: "Invert the dependency through a port interface or depend on the peer context's `api` unit.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::UnlistedDomainDep,
        group: LintGroup::Dependencies,
        default_level: LintLevel::Deny,
        summary: "External domain/api/kit dependencies are allow-listed in `foundations/domain-deps.txt`",
        why: "Unvetted third-party crates/packages in pure core pull in transitive host I/O and supply-chain risk.",
        how_to_fix: "Move the dependency to an adapter, or explicitly allow-list it in `foundations/domain-deps.txt`.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::CyclicDependency,
        group: LintGroup::Dependencies,
        default_level: LintLevel::Deny,
        summary: "Workspace and Tier-0 dependency graph is strictly acyclic",
        why: "Dependency cycles prevent independent compilation, layering, and clean extraction.",
        how_to_fix: "Extract shared types into `kit`/`api` or invert one edge through a port.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::TestDepInProd,
        group: LintGroup::Dependencies,
        default_level: LintLevel::Deny,
        summary: "Testing units (`kit-testing`, `test`) stay in dev-dependencies",
        why: "Shipping test harnesses or fakes in production dependencies bloats binaries and risks test-only shortcuts in prod.",
        how_to_fix: "Move testing units from `dependencies` to `dev-dependencies`.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::LeakedConfinedDep,
        group: LintGroup::Dependencies,
        default_level: LintLevel::Deny,
        summary: "Vendor dependencies listed in `foundations/confined.toml` stay in their designated adapter",
        why: "Confining vendor SDKs/drivers to one adapter makes them swappable without touching domain or app code.",
        how_to_fix: "Remove the vendor dependency and route through the designated adapter's port.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::MissingAdapterMetadata,
        group: LintGroup::Boundaries,
        default_level: LintLevel::Deny,
        summary: "Driven adapters declare `port = \"<ctx>::<Port>\"` (and `calls` for cross-context app deps)",
        why: "Explicit port and cross-context call declarations keep quantum boundaries auditable.",
        how_to_fix: "Declare `port = \"<ctx>::<Port>\"` (and `calls = \"<target_ctx>\"` when calling another context's app).",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::CrossQuantumSyncCall,
        group: LintGroup::Boundaries,
        default_level: LintLevel::Deny,
        summary: "Synchronous cross-context calls stay inside one entry quantum's `contexts`",
        why: "Synchronous calls across independently deployed quanta introduce hidden distributed coupling.",
        how_to_fix: "List both contexts in the same `entry` quantum's `contexts`, or switch to asynchronous published facts.",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    LintInfo {
        lint: Lint::UngrantedAmbientAuthority,
        group: LintGroup::Authority,
        default_level: LintLevel::Deny,
        summary: "Ambient host authority is granted in `foundations/ambient.toml` (and synced to clippy/caps)",
        why: "Confining clocks, RNG, env, filesystem, and network authority enforces least privilege and deterministic testing.",
        how_to_fix: "Inject the capability via a port or grant it explicitly in `foundations/ambient.toml` and run `arch-check ambient`.",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::Ast,
        blood: Enforcement::GraphAndCompiler,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::MissingNegativeFixture,
        group: LintGroup::Hygiene,
        default_level: LintLevel::Deny,
        summary: "Negative fixtures prove every custom lint fails with its expected lint name",
        why: "An untested lint can silently stop catching violations after refactors.",
        how_to_fix: "Add or fix a negative fixture directory named after the lint under `tests/fixtures/`.",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
    LintInfo {
        lint: Lint::TestReadsRepoFiles,
        group: LintGroup::Structure,
        default_level: LintLevel::Deny,
        summary: "Tests never read committed repo files outside `fixtures/` and temp dirs",
        why: "Tests that read source code, manifests, or docs couple verification to file layout and implementation details instead of observable behavior.",
        how_to_fix: "Test behavior through the public API using in-memory inputs, `fixtures/`, or temp directories; move structural checks into `arch-check`.",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    LintInfo {
        lint: Lint::ImplementationComment,
        group: LintGroup::Hygiene,
        default_level: LintLevel::Deny,
        summary: "No implementation comments (`//`, `/* */`) in `src/` or `tests/`; keep doc comments (`///`, `//!`, `/** */`) and `covers:` annotations",
        why: "Inline implementation comments drift from code and obscure intent that should be expressed directly through clear naming, types, and structure.",
        how_to_fix: "Delete the implementation comment (or extract a well-named helper/type); public doc comments (`///`, `//!`, `/** */`) and test `covers:` lines remain allowed.",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
];

#[must_use]
pub const fn lint_catalog() -> &'static [LintInfo] {
    &CATALOG
}

#[must_use]
pub const fn lint_info(lint: Lint) -> &'static LintInfo {
    match lint {
        Lint::ImpureCore => &CATALOG[0],
        Lint::UnsafeEscape => &CATALOG[1],
        Lint::MissingUnitMetadata => &CATALOG[2],
        Lint::ConsoleOutputInCore => &CATALOG[3],
        Lint::AsyncInDomain => &CATALOG[4],
        Lint::InlineCoreTests => &CATALOG[5],
        Lint::SilentLintSuppression => &CATALOG[6],
        Lint::CompatShim => &CATALOG[7],
        Lint::ExcessivePublicApi => &CATALOG[8],
        Lint::ForbiddenWorkspaceDep => &CATALOG[9],
        Lint::UnlistedDomainDep => &CATALOG[10],
        Lint::CyclicDependency => &CATALOG[11],
        Lint::TestDepInProd => &CATALOG[12],
        Lint::LeakedConfinedDep => &CATALOG[13],
        Lint::MissingAdapterMetadata => &CATALOG[14],
        Lint::CrossQuantumSyncCall => &CATALOG[15],
        Lint::UngrantedAmbientAuthority => &CATALOG[16],
        Lint::MissingNegativeFixture => &CATALOG[17],
        Lint::TestReadsRepoFiles => &CATALOG[18],
        Lint::ImplementationComment => &CATALOG[19],
    }
}
