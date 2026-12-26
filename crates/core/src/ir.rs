use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    TypeScript,
    Blood,
    Custom(String),
}

impl Language {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Blood => "blood",
            Self::Custom(name) => name.as_str(),
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "rust" | "rs" => Self::Rust,
            "typescript" | "ts" | "javascript" | "js" => Self::TypeScript,
            "blood" => Self::Blood,
            other => Self::Custom(String::from(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Kit,
    KitPorts,
    KitTesting,
    Test,
    Api,
    Domain,
    Ports,
    App,
    AdapterDriven,
    AdapterDriving,
    Entry,
    Shell,
    Checks,
}

impl Role {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "kit" => Some(Self::Kit),
            "kit-ports" => Some(Self::KitPorts),
            "kit-testing" => Some(Self::KitTesting),
            "test" => Some(Self::Test),
            "api" => Some(Self::Api),
            "domain" => Some(Self::Domain),
            "ports" => Some(Self::Ports),
            "app" => Some(Self::App),
            "adapter-driven" => Some(Self::AdapterDriven),
            "adapter-driving" => Some(Self::AdapterDriving),
            "entry" => Some(Self::Entry),
            "shell" => Some(Self::Shell),
            "checks" => Some(Self::Checks),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kit => "kit",
            Self::KitPorts => "kit-ports",
            Self::KitTesting => "kit-testing",
            Self::Test => "test",
            Self::Api => "api",
            Self::Domain => "domain",
            Self::Ports => "ports",
            Self::App => "app",
            Self::AdapterDriven => "adapter-driven",
            Self::AdapterDriving => "adapter-driving",
            Self::Entry => "entry",
            Self::Shell => "shell",
            Self::Checks => "checks",
        }
    }

    #[must_use]
    pub const fn is_pure_core(self) -> bool {
        matches!(self, Self::Domain | Self::Api | Self::Kit)
    }

    #[must_use]
    pub const fn is_core_no_console(self) -> bool {
        matches!(
            self,
            Self::Domain | Self::Api | Self::Kit | Self::KitPorts | Self::Ports | Self::App
        )
    }

    #[must_use]
    pub const fn is_ambient_scoped(self) -> bool {
        matches!(
            self,
            Self::Kit
                | Self::KitPorts
                | Self::Api
                | Self::Domain
                | Self::Ports
                | Self::App
                | Self::AdapterDriven
                | Self::AdapterDriving
        )
    }

    #[must_use]
    pub const fn is_api_budgeted(self) -> bool {
        matches!(self, Self::Domain | Self::Api | Self::Kit | Self::App)
    }

    #[must_use]
    pub const fn is_testing(self) -> bool {
        matches!(self, Self::KitTesting | Self::Test)
    }

    #[must_use]
    pub const fn allows_workspace_dep(self, dep: Self) -> bool {
        match self {
            Self::Kit | Self::Checks => false,
            Self::KitPorts | Self::Api | Self::KitTesting => matches!(dep, Self::Kit),
            Self::Domain => matches!(dep, Self::Kit | Self::Api),
            Self::Ports => matches!(dep, Self::Kit | Self::KitPorts | Self::Api | Self::Domain),
            Self::App => matches!(
                dep,
                Self::Kit | Self::KitPorts | Self::Api | Self::Domain | Self::Ports
            ),
            Self::AdapterDriven => matches!(
                dep,
                Self::Kit | Self::KitPorts | Self::Api | Self::Domain | Self::Ports | Self::App
            ),
            Self::AdapterDriving => matches!(dep, Self::Kit | Self::Api | Self::App),
            Self::Entry => matches!(
                dep,
                Self::Kit
                    | Self::KitPorts
                    | Self::Api
                    | Self::Domain
                    | Self::Ports
                    | Self::App
                    | Self::AdapterDriven
                    | Self::AdapterDriving
            ),
            Self::Shell => matches!(dep, Self::Kit | Self::Api),
            Self::Test => !matches!(dep, Self::Shell | Self::Checks),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactKind {
    HostImport,
    HostGlobal,
    UnsafeEscape,
    ConsoleOutput,
    AsyncConstruct,
    InlineTest,
    LintSuppression,
    Deprecation,
    AmbientImport,
    AmbientRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFact {
    pub kind: FactKind,
    pub path: String,
    pub line: usize,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryExports {
    pub path: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub name: String,
    pub manifest_path: String,
    pub dir_path: String,
    pub language: Language,
    pub role: Option<Role>,
    pub raw_role: Option<String>,
    pub context: Option<String>,
    pub port: Option<String>,
    pub calls: Option<String>,
    pub contexts: Vec<String>,
    pub ffi_adr: Option<String>,
    pub max_pub_items: Option<usize>,
    pub prod_deps: Vec<String>,
    pub dev_deps: Vec<String>,
    pub caps: Vec<String>,
    pub is_tier0_file_unit: bool,
    pub has_workspace_lints: bool,
    pub has_tsconfig: bool,
    pub require_no_std: bool,
    pub has_no_std: Option<bool>,
    pub has_extern_std: bool,
    pub lib_path: Option<String>,
    pub clippy_toml_path: Option<String>,
    pub clippy_toml_content: Option<String>,
    pub entry_exports: Vec<EntryExports>,
    pub src_test_files: Vec<String>,
    pub facts: Vec<SourceFact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AmbientAuthority {
    pub name: String,
    pub cap: Option<String>,
    pub paths: Vec<String>,
    pub types: Vec<String>,
    pub globals: Vec<String>,
    pub imports: Vec<String>,
    pub granted: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfinedRule {
    pub pattern: String,
    pub adapter: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BloodConfig {
    pub present: bool,
    pub has_arch_toml: bool,
    pub arch_toml_empty: bool,
    pub has_blood_lint_json: bool,
    pub blood_lint_lexicon_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkdownDoc {
    pub path: String,
    pub content: String,
    pub is_adr: bool,
    pub is_spec_readme: bool,
    pub is_architecture_md: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCoverRef {
    pub path: String,
    pub line: usize,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RepoSnapshot {
    pub units: Vec<Unit>,
    pub domain_deps_allow: Vec<String>,
    pub ambient_authorities: Vec<AmbientAuthority>,
    pub confined_rules: Vec<ConfinedRule>,
    pub blood_config: BloodConfig,
    pub docs: Vec<MarkdownDoc>,
    pub test_covers: Vec<TestCoverRef>,
    pub existing_paths: BTreeSet<String>,
}
