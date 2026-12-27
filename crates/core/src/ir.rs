use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    TypeScript,
}

impl Language {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "rust" | "rs" => Some(Self::Rust),
            "typescript" | "ts" | "javascript" | "js" => Some(Self::TypeScript),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Kit,
    Api,
    Domain,
    App,
    Entry,
    Test,
}

impl Role {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "kit" => Some(Self::Kit),
            "api" => Some(Self::Api),
            "domain" => Some(Self::Domain),
            "app" => Some(Self::App),
            "entry" => Some(Self::Entry),
            "test" => Some(Self::Test),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kit => "kit",
            Self::Api => "api",
            Self::Domain => "domain",
            Self::App => "app",
            Self::Entry => "entry",
            Self::Test => "test",
        }
    }

    #[must_use]
    pub const fn is_pure_core(self) -> bool {
        matches!(self, Self::Domain | Self::Api | Self::Kit)
    }

    #[must_use]
    pub const fn is_testing(self) -> bool {
        matches!(self, Self::Test)
    }

    #[must_use]
    pub const fn allows_workspace_dep(self, dep: Self) -> bool {
        match self {
            Self::Kit => false,
            Self::Api => matches!(dep, Self::Kit),
            Self::Domain => matches!(dep, Self::Kit | Self::Api),
            Self::App => matches!(dep, Self::Kit | Self::Api | Self::Domain),
            Self::Entry => matches!(dep, Self::Kit | Self::Api | Self::Domain | Self::App),
            Self::Test => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UnitKind {
    Tier0File { language: Language },
    RustCrate { has_workspace_lints: bool },
    TypeScriptPackage { has_tsconfig: bool },
}

impl UnitKind {
    #[must_use]
    pub const fn language(self) -> Language {
        match self {
            Self::Tier0File { language } => language,
            Self::RustCrate { .. } => Language::Rust,
            Self::TypeScriptPackage { .. } => Language::TypeScript,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub name: String,
    pub manifest_path: String,
    pub kind: UnitKind,
    pub role: Option<Role>,
    pub context: Option<String>,
    pub prod_deps: Vec<String>,
    pub src_test_files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestIssue {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalPathDep {
    pub manifest_path: String,
    pub dep_name: String,
    pub raw_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RepoSnapshot {
    pub units: Vec<Unit>,
    pub domain_deps_allow: Vec<String>,
    pub metadata_issues: Vec<ManifestIssue>,
    pub scope_issues: Vec<ManifestIssue>,
    pub external_path_deps: Vec<ExternalPathDep>,
    pub lint_config: crate::rules::LintConfig,
}
