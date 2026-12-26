use alloc::string::String;
use core::fmt;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RuleId {
    #[serde(rename = "F1.1")]
    F1_1,
    #[serde(rename = "F1.2")]
    F1_2,
    #[serde(rename = "F1.5")]
    F1_5,
    #[serde(rename = "F2.3")]
    F2_3,
    #[serde(rename = "F2.9")]
    F2_9,
    #[serde(rename = "F2.12")]
    F2_12,
    #[serde(rename = "F3.1")]
    F3_1,
    #[serde(rename = "F3.2")]
    F3_2,
    #[serde(rename = "F3.3")]
    F3_3,
    #[serde(rename = "F4.1")]
    F4_1,
    #[serde(rename = "F4.2")]
    F4_2,
    #[serde(rename = "F4.3")]
    F4_3,
    #[serde(rename = "F4.4")]
    F4_4,
    #[serde(rename = "F4.5")]
    F4_5,
    #[serde(rename = "F4.6")]
    F4_6,
    #[serde(rename = "F4.7")]
    F4_7,
    #[serde(rename = "F5.3")]
    F5_3,
    #[serde(rename = "F7.4")]
    F7_4,
    #[serde(rename = "F7.5")]
    F7_5,
    #[serde(rename = "F7.6")]
    F7_6,
    #[serde(rename = "F7.7")]
    F7_7,
    #[serde(rename = "F7.8")]
    F7_8,
    #[serde(rename = "F7.9")]
    F7_9,
}

impl RuleId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::F1_1 => "F1.1",
            Self::F1_2 => "F1.2",
            Self::F1_5 => "F1.5",
            Self::F2_3 => "F2.3",
            Self::F2_9 => "F2.9",
            Self::F2_12 => "F2.12",
            Self::F3_1 => "F3.1",
            Self::F3_2 => "F3.2",
            Self::F3_3 => "F3.3",
            Self::F4_1 => "F4.1",
            Self::F4_2 => "F4.2",
            Self::F4_3 => "F4.3",
            Self::F4_4 => "F4.4",
            Self::F4_5 => "F4.5",
            Self::F4_6 => "F4.6",
            Self::F4_7 => "F4.7",
            Self::F5_3 => "F5.3",
            Self::F7_4 => "F7.4",
            Self::F7_5 => "F7.5",
            Self::F7_6 => "F7.6",
            Self::F7_7 => "F7.7",
            Self::F7_8 => "F7.8",
            Self::F7_9 => "F7.9",
        }
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
pub struct RuleInfo {
    pub id: RuleId,
    pub summary: &'static str,
    pub rust: Enforcement,
    pub typescript: Enforcement,
    pub blood: Enforcement,
    pub generic: Enforcement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub rule: RuleId,
    pub path: String,
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{} {}:{}: {}", self.rule, self.path, line, self.message),
            None => write!(f, "{} {}: {}", self.rule, self.path, self.message),
        }
    }
}

const CATALOG: [RuleInfo; 23] = [
    RuleInfo {
        id: RuleId::F1_1,
        summary: "Pure hostless domain/api/kit core (no host imports, host globals, std, or non-empty caps)",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::Ast,
        blood: Enforcement::GraphAndAst,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F1_2,
        summary: "No unsafe or unsound type escapes (`unsafe`, `any`, `ffi`) outside checks",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::AstAndCompiler,
        blood: Enforcement::AstAndCompiler,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F1_5,
        summary: "Explicit unit role metadata and required language toolchain configuration",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F2_3,
        summary: "No stdout/stderr/console output in domain/api/kit/ports/app",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::AstAndCompiler,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F2_9,
        summary: "Domain stays synchronous (no async/await/Promise/spawn)",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F2_12,
        summary: "Domain/kit tests live outside `src/` (in `tests/`)",
        rust: Enforcement::GraphAndAst,
        typescript: Enforcement::Graph,
        blood: Enforcement::GraphAndAst,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F3_1,
        summary: "No silent lint or type suppressions in domain/api/kit `src/`",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F3_2,
        summary: "No deprecation or backward-compatibility shims (`#[deprecated]`, `@deprecated`, `TODO(compat)`)",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F3_3,
        summary: "Public API surface stays within minimal export budget (`max_pub_items`, default 12)",
        rust: Enforcement::Ast,
        typescript: Enforcement::Ast,
        blood: Enforcement::Ast,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F4_1,
        summary: "Workspace dependencies obey the role matrix and cross-context isolation",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F4_2,
        summary: "External domain/api/kit dependencies are allow-listed in `foundations/domain-deps.txt`",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F4_3,
        summary: "Workspace and Tier-0 dependency graph is strictly acyclic",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F4_4,
        summary: "Testing units (`kit-testing`, `test`) stay in dev-dependencies",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F4_5,
        summary: "Vendor dependencies listed in `foundations/confined.toml` stay in their designated adapter",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F4_6,
        summary: "Driven adapters declare `port = \"<ctx>::<Port>\"` (and `calls` for cross-context app deps)",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F4_7,
        summary: "Synchronous cross-context calls stay inside one entry quantum's `contexts`",
        rust: Enforcement::Graph,
        typescript: Enforcement::Graph,
        blood: Enforcement::Graph,
        generic: Enforcement::Graph,
    },
    RuleInfo {
        id: RuleId::F5_3,
        summary: "Ambient host authority is granted in `foundations/ambient.toml` (and synced to clippy/caps)",
        rust: Enforcement::AstAndCompiler,
        typescript: Enforcement::Ast,
        blood: Enforcement::GraphAndCompiler,
        generic: Enforcement::Plugin,
    },
    RuleInfo {
        id: RuleId::F7_4,
        summary: "Negative fixtures prove every custom check fails with its expected rule ID",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
    RuleInfo {
        id: RuleId::F7_5,
        summary: "Test `covers:` annotations resolve to defined spec IDs in `spec/README.md`",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
    RuleInfo {
        id: RuleId::F7_6,
        summary: "ADRs under `docs/adr/` are current (`Accepted`|`Proposed`) with Date, Decision, Revisit When, Trade-offs table, and index parity",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
    RuleInfo {
        id: RuleId::F7_7,
        summary: "Relative Markdown links resolve to existing files on disk",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
    RuleInfo {
        id: RuleId::F7_8,
        summary: "Spec IDs in `spec/README.md` are unique and every property/slice reference resolves",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
    RuleInfo {
        id: RuleId::F7_9,
        summary: "Docs stay high-level: no implementation-detail literals (LOC budgets, durations/TTLs, percentages, Unix modes, HTTP codes, loopback/ports, pinned versions, or seed files)",
        rust: Enforcement::Universal,
        typescript: Enforcement::Universal,
        blood: Enforcement::Universal,
        generic: Enforcement::Universal,
    },
];

#[must_use]
pub const fn rule_catalog() -> &'static [RuleInfo] {
    &CATALOG
}
