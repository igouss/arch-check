use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use arch_check_core::ir::{
    ExternalPathDep, Language, ManifestIssue, RepoSnapshot, Role, Unit, UnitKind,
};
use serde::Deserialize;

const IGNORED_DIRS: &[&str] = &[".git", "target", "node_modules", "dist", "repos"];
const NON_SOURCE_DIRS: &[&str] = &["test", "tests", "fixtures", "scripts", "docs", "foundations"];

fn to_posix(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

fn rel_posix(root: &Path, full: &Path) -> String {
    let rel = full.strip_prefix(root).unwrap_or(full);
    let s = to_posix(rel);
    if s.is_empty() {
        String::from(".")
    } else {
        s
    }
}

fn is_ignored_dir_name(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

fn is_non_source_dir_name(name: &str) -> bool {
    is_ignored_dir_name(name) || NON_SOURCE_DIRS.contains(&name) || name.starts_with('.')
}

fn collect_files<F>(dir: &Path, predicate: &F, out: &mut Vec<PathBuf>)
where
    F: Fn(&Path) -> bool,
{
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    sorted.sort();
    for path in sorted {
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_ignored_dir_name)
            {
                continue;
            }
            collect_files(&path, predicate, out);
        } else if predicate(&path) {
            out.push(path);
        }
    }
}

fn collect_tier0_source_files<F>(dir: &Path, predicate: &F, out: &mut Vec<PathBuf>)
where
    F: Fn(&Path) -> bool,
{
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sorted: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    sorted.sort();
    for path in sorted {
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(is_non_source_dir_name)
            {
                continue;
            }
            collect_tier0_source_files(&path, predicate, out);
        } else if predicate(&path) {
            out.push(path);
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ArchTomlFile {
    #[serde(default)]
    tier: Option<u8>,
    #[serde(default)]
    lints: BTreeMap<String, String>,
    #[serde(default)]
    unit: Vec<ArchTomlUnit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchTomlUnit {
    name: String,
    #[serde(default = "default_dot")]
    path: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    context: Option<String>,
    #[serde(default)]
    prod_deps: Vec<String>,
    #[serde(default)]
    files: Vec<String>,
}

fn default_dot() -> String {
    String::from(".")
}

#[derive(Deserialize, Default)]
struct CargoWorkspace {
    #[serde(default)]
    members: Vec<String>,
    #[serde(default, rename = "default-members")]
    default_members: Vec<String>,
    #[serde(default)]
    dependencies: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize, Default)]
struct CargoTarget {
    path: Option<String>,
}

#[derive(Deserialize, Default)]
struct CargoManifest {
    workspace: Option<CargoWorkspace>,
    package: Option<CargoPackage>,
    lib: Option<CargoTarget>,
    #[serde(default)]
    bin: Vec<CargoTarget>,
    lints: Option<CargoLints>,
    #[serde(default)]
    dependencies: BTreeMap<String, toml::Value>,
    #[serde(default, rename = "dev-dependencies")]
    dev_dependencies: BTreeMap<String, toml::Value>,
    #[serde(default, rename = "build-dependencies")]
    build_dependencies: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize, Default)]
struct CargoPackage {
    name: Option<String>,
    metadata: Option<CargoMetadata>,
}

#[derive(Deserialize, Default)]
struct CargoMetadata {
    arch: Option<toml::Value>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ArchMetaToml {
    role: Option<String>,
    context: Option<String>,
}

#[derive(Deserialize, Default)]
struct CargoLints {
    #[serde(default)]
    workspace: bool,
    rust: Option<toml::Value>,
}

#[derive(Deserialize, Default)]
struct PackageJson {
    name: Option<String>,
    arch: Option<serde_json::Value>,
    #[serde(default)]
    dependencies: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "devDependencies")]
    dev_dependencies: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "peerDependencies")]
    peer_dependencies: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "optionalDependencies")]
    optional_dependencies: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ArchMetaJson {
    role: Option<String>,
    context: Option<String>,
}

#[derive(Deserialize, Default)]
struct TsConfig {
    #[serde(default)]
    extends: Option<serde_json::Value>,
    #[serde(default)]
    include: Option<Vec<String>>,
    #[serde(default)]
    files: Option<Vec<String>>,
    #[serde(default)]
    references: Option<Vec<serde_json::Value>>,
}

fn escapes_repo_root(root: &Path, manifest_dir: &Path, raw_path: &str) -> bool {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return false;
    }
    let candidate = Path::new(trimmed);
    if candidate.is_absolute() {
        return !candidate.starts_with(root);
    }

    let base_rel = manifest_dir.strip_prefix(root).unwrap_or(Path::new(""));
    let mut depth: Vec<String> = Vec::new();
    for comp in base_rel.components() {
        if let Component::Normal(seg) = comp {
            depth.push(seg.to_string_lossy().into_owned());
        }
    }
    for comp in candidate.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(seg) => depth.push(seg.to_string_lossy().into_owned()),
            Component::ParentDir => {
                if depth.pop().is_none() {
                    return true;
                }
            }
            Component::RootDir | Component::Prefix(_) => return true,
        }
    }
    false
}

fn collect_cargo_external_paths(
    root: &Path,
    manifest_dir: &Path,
    manifest_rel: &str,
    deps: &BTreeMap<String, toml::Value>,
    out: &mut Vec<ExternalPathDep>,
) {
    for (alias, val) in deps {
        let Some(tbl) = val.as_table() else {
            continue;
        };
        let Some(raw_path) = tbl.get("path").and_then(toml::Value::as_str) else {
            continue;
        };
        if escapes_repo_root(root, manifest_dir, raw_path) {
            let dep_name = tbl
                .get("package")
                .and_then(toml::Value::as_str)
                .map_or_else(|| alias.clone(), str::to_owned);
            out.push(ExternalPathDep {
                manifest_path: manifest_rel.to_owned(),
                dep_name,
                raw_path: raw_path.to_owned(),
            });
        }
    }
}

fn collect_npm_external_paths(
    root: &Path,
    manifest_dir: &Path,
    manifest_rel: &str,
    deps: &BTreeMap<String, serde_json::Value>,
    out: &mut Vec<ExternalPathDep>,
) {
    for (dep_name, val) in deps {
        let Some(spec) = val.as_str() else {
            continue;
        };
        let raw_path = spec
            .strip_prefix("file:")
            .or_else(|| spec.strip_prefix("link:"));
        let Some(raw_path) = raw_path else {
            continue;
        };
        if escapes_repo_root(root, manifest_dir, raw_path) {
            out.push(ExternalPathDep {
                manifest_path: manifest_rel.to_owned(),
                dep_name: dep_name.clone(),
                raw_path: spec.to_owned(),
            });
        }
    }
}

fn load_domain_deps(root: &Path) -> Vec<String> {
    let path = root.join("foundations/domain-deps.txt");
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn load_arch_toml(
    root: &Path,
    metadata_issues: &mut Vec<ManifestIssue>,
) -> Option<ArchTomlFile> {
    let path = root.join("foundations/arch.toml");
    let Ok(content) = fs::read_to_string(path) else {
        return None;
    };
    match toml::from_str::<ArchTomlFile>(&content) {
        Ok(parsed) => {
            if let Some(tier) = parsed.tier
                && tier > 2
            {
                metadata_issues.push(ManifestIssue {
                    path: String::from("foundations/arch.toml"),
                    message: format!("Invalid `tier = {tier}` (expected 0, 1, or 2)."),
                });
            }
            Some(parsed)
        }
        Err(err) => {
            metadata_issues.push(ManifestIssue {
                path: String::from("foundations/arch.toml"),
                message: format!("Invalid `foundations/arch.toml`: {err}"),
            });
            None
        }
    }
}

fn load_lint_config(
    parsed: Option<&ArchTomlFile>,
    metadata_issues: &mut Vec<ManifestIssue>,
) -> arch_check_core::LintConfig {
    let mut cfg = arch_check_core::LintConfig::default();
    let Some(parsed) = parsed else {
        return cfg;
    };
    let mut groups = Vec::new();
    let mut singles = Vec::new();
    for (target, raw_level) in &parsed.lints {
        let Some(level) = arch_check_core::LintLevel::parse(raw_level) else {
            metadata_issues.push(ManifestIssue {
                path: String::from("foundations/arch.toml"),
                message: format!(
                    "Invalid lint level `{raw_level}` for `{target}` (expected allow|warn|deny)."
                ),
            });
            continue;
        };
        let norm = target.trim().strip_prefix("arch::").unwrap_or(target.trim());
        if norm == "all" || norm == "warnings" {
            if let Err(err) = cfg.apply(target, level) {
                metadata_issues.push(ManifestIssue {
                    path: String::from("foundations/arch.toml"),
                    message: err,
                });
            }
        } else if arch_check_core::rules::LintGroup::parse(norm).is_some() {
            groups.push((target.as_str(), level));
        } else {
            singles.push((target.as_str(), level));
        }
    }
    for (target, level) in groups {
        if let Err(err) = cfg.apply(target, level) {
            metadata_issues.push(ManifestIssue {
                path: String::from("foundations/arch.toml"),
                message: err,
            });
        }
    }
    for (target, level) in singles {
        if let Err(err) = cfg.apply(target, level) {
            metadata_issues.push(ManifestIssue {
                path: String::from("foundations/arch.toml"),
                message: err,
            });
        }
    }
    cfg
}

pub fn scan_repo(root: &Path) -> RepoSnapshot {
    let mut snapshot = RepoSnapshot {
        domain_deps_allow: load_domain_deps(root),
        ..RepoSnapshot::default()
    };

    let arch_toml = load_arch_toml(root, &mut snapshot.metadata_issues);
    snapshot.lint_config = load_lint_config(arch_toml.as_ref(), &mut snapshot.metadata_issues);

    let mut discovered_dirs: BTreeSet<String> = BTreeSet::new();

    scan_rust_crates(root, &mut snapshot, &mut discovered_dirs);
    scan_ts_packages(root, &mut snapshot, &mut discovered_dirs);
    scan_arch_toml(root, arch_toml, &mut snapshot, &discovered_dirs);
    scan_root_package_json_paths(root, &mut snapshot);

    snapshot
}

fn resolve_cargo_dep_names(deps: &BTreeMap<String, toml::Value>) -> Vec<String> {
    deps.iter()
        .map(|(alias, val)| {
            val.as_table()
                .and_then(|tbl| tbl.get("package"))
                .and_then(toml::Value::as_str)
                .map_or_else(|| alias.clone(), str::to_owned)
        })
        .collect()
}

fn expand_workspace_entries(root: &Path, entries: &[String]) -> BTreeSet<String> {
    let mut resolved = BTreeSet::new();
    for member in entries {
        let trimmed = member.trim_matches('/');
        if let Some(prefix) = trimmed.strip_suffix("/*") {
            let parent = if prefix.is_empty() {
                root.to_path_buf()
            } else {
                root.join(prefix)
            };
            if let Ok(dir_entries) = fs::read_dir(&parent) {
                for entry in dir_entries.flatten() {
                    if entry.path().join("Cargo.toml").is_file() {
                        resolved.insert(rel_posix(root, &entry.path()));
                    }
                }
            }
        } else if trimmed.is_empty() || trimmed == "." {
            resolved.insert(String::from("."));
        } else {
            resolved.insert(trimmed.to_owned());
        }
    }
    resolved
}

fn collect_rust_manifests(root: &Path, snapshot: &mut RepoSnapshot) -> Vec<PathBuf> {
    let mut manifests = BTreeSet::new();
    let root_cargo = root.join("Cargo.toml");
    let has_arch_toml = root.join("foundations/arch.toml").exists();

    if let Ok(content) = fs::read_to_string(&root_cargo)
        && let Ok(parsed) = toml::from_str::<CargoManifest>(&content)
    {
        if let Some(ws) = &parsed.workspace {
            collect_cargo_external_paths(
                root,
                root,
                "Cargo.toml",
                &ws.dependencies,
                &mut snapshot.external_path_deps,
            );
            let member_dirs = expand_workspace_entries(root, &ws.members);
            for dir in &member_dirs {
                let candidate = if dir == "." {
                    root_cargo.clone()
                } else {
                    root.join(dir).join("Cargo.toml")
                };
                if candidate.is_file() {
                    manifests.insert(candidate);
                }
            }

            if parsed.package.is_some() && !member_dirs.is_empty() {
                let mut expected_defaults = member_dirs.clone();
                expected_defaults.insert(String::from("."));
                let actual_defaults = expand_workspace_entries(root, &ws.default_members);
                let missing: Vec<&str> = expected_defaults
                    .iter()
                    .filter(|m| !actual_defaults.contains(m.as_str()))
                    .map(String::as_str)
                    .collect();
                if !missing.is_empty() {
                    snapshot.scope_issues.push(ManifestIssue {
                        path: String::from("Cargo.toml"),
                        message: format!(
                            "Root Cargo.toml defines both [package] and [workspace]; include {} in `workspace.default-members` so plain `cargo test`/`cargo clippy` do not silently skip workspace members.",
                            missing.join(", ")
                        ),
                    });
                }
            }
        }
        if let Some(pkg) = &parsed.package {
            let has_arch_meta = pkg.metadata.as_ref().and_then(|m| m.arch.as_ref()).is_some();
            if has_arch_meta || parsed.workspace.is_some() || !has_arch_toml {
                manifests.insert(root_cargo);
            }
        }
    }

    let crates_dir = root.join("crates");
    if crates_dir.is_dir() {
        let mut under_crates = Vec::new();
        collect_files(
            &crates_dir,
            &|p| p.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml"),
            &mut under_crates,
        );
        manifests.extend(under_crates);
    }

    manifests.into_iter().collect()
}

fn is_rust_test_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|fname| {
            fname.ends_with("_test.rs") || fname.ends_with("_tests.rs") || fname == "tests.rs"
        })
}

fn is_rust_source_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    path.extension().and_then(|e| e.to_str()) == Some("rs")
        && name != "build.rs"
        && !is_rust_test_file(path)
}

fn scan_rust_crates(
    root: &Path,
    snapshot: &mut RepoSnapshot,
    discovered_dirs: &mut BTreeSet<String>,
) {
    let manifests = collect_rust_manifests(root, snapshot);
    if manifests.is_empty() {
        return;
    }

    for manifest_path in manifests {
        let Ok(content) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let manifest_rel = rel_posix(root, &manifest_path);
        let parsed: CargoManifest = toml::from_str(&content).unwrap_or_default();
        let Some(crate_dir) = manifest_path.parent() else {
            continue;
        };

        collect_cargo_external_paths(
            root,
            crate_dir,
            &manifest_rel,
            &parsed.dependencies,
            &mut snapshot.external_path_deps,
        );
        collect_cargo_external_paths(
            root,
            crate_dir,
            &manifest_rel,
            &parsed.dev_dependencies,
            &mut snapshot.external_path_deps,
        );
        collect_cargo_external_paths(
            root,
            crate_dir,
            &manifest_rel,
            &parsed.build_dependencies,
            &mut snapshot.external_path_deps,
        );

        let dev_dep_names: BTreeSet<String> =
            resolve_cargo_dep_names(&parsed.dev_dependencies).into_iter().collect();
        for prod in resolve_cargo_dep_names(&parsed.dependencies) {
            if dev_dep_names.contains(&prod) {
                snapshot.metadata_issues.push(ManifestIssue {
                    path: manifest_rel.clone(),
                    message: format!(
                        "Dependency \"{prod}\" is declared in both `[dependencies]` and `[dev-dependencies]`."
                    ),
                });
            }
        }
        for target in parsed.lib.iter().chain(parsed.bin.iter()) {
            if let Some(target_path) = &target.path
                && !crate_dir.join(target_path).is_file()
            {
                snapshot.metadata_issues.push(ManifestIssue {
                    path: manifest_rel.clone(),
                    message: format!("Declared Cargo target path `{target_path}` does not exist."),
                });
            }
        }

        let Some(pkg) = parsed.package else {
            continue;
        };
        let name = pkg.name.unwrap_or_else(|| {
            crate_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_owned()
        });
        let arch = parse_cargo_arch_meta(
            pkg.metadata.and_then(|m| m.arch),
            &manifest_rel,
            &mut snapshot.metadata_issues,
        );
        let role = parse_role_checked(
            arch.as_ref().and_then(|a| a.role.as_deref()),
            &manifest_rel,
            &mut snapshot.metadata_issues,
        );
        discovered_dirs.insert(rel_posix(root, crate_dir));

        let src_dir = crate_dir.join("src");
        let mut src_test_files = Vec::new();
        let mut test_paths = Vec::new();
        collect_files(&src_dir, &is_rust_test_file, &mut test_paths);
        for p in test_paths {
            src_test_files.push(rel_posix(root, &p));
        }

        let has_workspace_lints = parsed
            .lints
            .is_some_and(|l| l.workspace || l.rust.is_some());

        snapshot.units.push(Unit {
            name,
            manifest_path: manifest_rel,
            kind: UnitKind::RustCrate {
                has_workspace_lints,
            },
            role,
            context: arch.and_then(|a| a.context),
            prod_deps: resolve_cargo_dep_names(&parsed.dependencies),
            src_test_files,
        });
    }
}

fn parse_cargo_arch_meta(
    raw: Option<toml::Value>,
    manifest_rel: &str,
    metadata_issues: &mut Vec<ManifestIssue>,
) -> Option<ArchMetaToml> {
    let value = raw?;
    match value.clone().try_into::<ArchMetaToml>() {
        Ok(parsed) => Some(parsed),
        Err(err) => {
            metadata_issues.push(ManifestIssue {
                path: manifest_rel.to_owned(),
                message: format!("Invalid `[package.metadata.arch]`: {err}"),
            });
            value.as_table().map(|tbl| ArchMetaToml {
                role: tbl.get("role").and_then(toml::Value::as_str).map(str::to_owned),
                context: tbl
                    .get("context")
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned),
            })
        }
    }
}

fn parse_json_arch_meta(
    raw: Option<serde_json::Value>,
    manifest_rel: &str,
    metadata_issues: &mut Vec<ManifestIssue>,
) -> Option<ArchMetaJson> {
    let value = raw?;
    match serde_json::from_value::<ArchMetaJson>(value.clone()) {
        Ok(parsed) => Some(parsed),
        Err(err) => {
            metadata_issues.push(ManifestIssue {
                path: manifest_rel.to_owned(),
                message: format!("Invalid `\"arch\"` metadata in package.json: {err}"),
            });
            value.as_object().map(|obj| ArchMetaJson {
                role: obj
                    .get("role")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                context: obj
                    .get("context")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
            })
        }
    }
}

fn parse_role_checked(
    raw: Option<&str>,
    manifest_rel: &str,
    metadata_issues: &mut Vec<ManifestIssue>,
) -> Option<Role> {
    let raw_role = raw?;
    let parsed = Role::parse(raw_role);
    if parsed.is_none() {
        metadata_issues.push(ManifestIssue {
            path: manifest_rel.to_owned(),
            message: format!(
                "Invalid arch role `{raw_role}` (expected kit|api|domain|app|entry|test)."
            ),
        });
    }
    parsed
}

fn is_ts_js_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
    )
}

fn is_ts_test_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    is_ts_js_file(path) && (name.contains(".test.") || name.contains(".spec."))
}

fn is_ts_source_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let is_ts = matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("ts" | "tsx" | "mts" | "cts")
    );
    is_ts && !name.ends_with(".d.ts") && !name.contains(".config.") && !is_ts_test_file(path)
}

#[derive(Clone, Copy)]
enum JsoncLexState {
    Code,
    String,
    StringEscape,
}

fn strip_jsonc(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut no_comments = String::with_capacity(input.len());
    let mut state = JsoncLexState::Code;
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        match state {
            JsoncLexState::StringEscape => {
                no_comments.push(ch);
                state = JsoncLexState::String;
                i += 1;
            }
            JsoncLexState::String => {
                no_comments.push(ch);
                state = match ch {
                    '\\' => JsoncLexState::StringEscape,
                    '"' => JsoncLexState::Code,
                    _ => JsoncLexState::String,
                };
                i += 1;
            }
            JsoncLexState::Code => {
                if ch == '"' {
                    state = JsoncLexState::String;
                    no_comments.push(ch);
                    i += 1;
                } else if ch == '/' && chars.get(i + 1) == Some(&'/') {
                    i += 2;
                    while i < chars.len() && chars[i] != '\n' {
                        i += 1;
                    }
                } else if ch == '/' && chars.get(i + 1) == Some(&'*') {
                    i += 2;
                    while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                        i += 1;
                    }
                    i = (i + 2).min(chars.len());
                } else {
                    no_comments.push(ch);
                    i += 1;
                }
            }
        }
    }

    let stripped: Vec<char> = no_comments.chars().collect();
    let mut clean = String::with_capacity(no_comments.len());
    let mut comma_state = JsoncLexState::Code;
    for (idx, &ch) in stripped.iter().enumerate() {
        match comma_state {
            JsoncLexState::StringEscape => {
                clean.push(ch);
                comma_state = JsoncLexState::String;
            }
            JsoncLexState::String => {
                clean.push(ch);
                comma_state = match ch {
                    '\\' => JsoncLexState::StringEscape,
                    '"' => JsoncLexState::Code,
                    _ => JsoncLexState::String,
                };
            }
            JsoncLexState::Code => {
                if ch == '"' {
                    comma_state = JsoncLexState::String;
                    clean.push(ch);
                } else if ch == ','
                    && stripped[idx + 1..]
                        .iter()
                        .find(|c| !c.is_whitespace())
                        .is_some_and(|next| matches!(next, '}' | ']'))
                {
                    continue;
                } else {
                    clean.push(ch);
                }
            }
        }
    }
    clean
}

fn match_segment(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_p: Option<usize> = None;
    let mut star_t = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            pi += 1;
            star_t = ti;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn match_glob_segments(pat: &[&str], path: &[&str]) -> bool {
    if pat.is_empty() {
        return path.is_empty();
    }
    if pat[0] == "**" {
        if match_glob_segments(&pat[1..], path) {
            return true;
        }
        if !path.is_empty() {
            return match_glob_segments(pat, &path[1..]);
        }
        return false;
    }
    if path.is_empty() {
        return false;
    }
    match_segment(pat[0], path[0]) && match_glob_segments(&pat[1..], &path[1..])
}

fn tsconfig_pattern_matches(pattern: &str, rel_files: &[String], unit_dir: &Path) -> bool {
    let norm = pattern.trim().trim_start_matches("./").trim_end_matches('/');
    if norm.is_empty() {
        return !rel_files.is_empty();
    }
    if !norm.contains('*') && !norm.contains('?') {
        let exact = unit_dir.join(norm);
        if exact.is_file() {
            return true;
        }
        if exact.is_dir() {
            let prefix = format!("{norm}/");
            return rel_files.iter().any(|f| f.starts_with(&prefix));
        }
        return false;
    }

    let pat_segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    rel_files.iter().any(|rel| {
        let path_segs: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
        match_glob_segments(&pat_segs, &path_segs)
    })
}

fn validate_tsconfig(root: &Path, unit_dir: &Path, scope_issues: &mut Vec<ManifestIssue>) {
    let tsconfig_path = unit_dir.join("tsconfig.json");
    if !tsconfig_path.is_file() {
        return;
    }
    let rel_tsconfig = rel_posix(root, &tsconfig_path);
    let Ok(raw) = fs::read_to_string(&tsconfig_path) else {
        return;
    };
    let sanitized = strip_jsonc(&raw);
    let parsed = match serde_json::from_str::<TsConfig>(&sanitized) {
        Ok(cfg) => cfg,
        Err(err) => {
            scope_issues.push(ManifestIssue {
                path: rel_tsconfig,
                message: format!("Failed to parse `tsconfig.json`: {err}"),
            });
            return;
        }
    };

    let has_references = parsed.references.as_ref().is_some_and(|r| !r.is_empty());

    if parsed.extends.is_some()
        && parsed.include.is_none()
        && parsed.files.is_none()
        && !has_references
    {
        scope_issues.push(ManifestIssue {
            path: rel_tsconfig,
            message: String::from(
                "`tsconfig.json` uses `extends` without explicit `include` or `files`; `tsc` may silently typecheck 0 files.",
            ),
        });
        return;
    }

    if let Some(files) = &parsed.files {
        if files.is_empty() && parsed.include.is_none() && !has_references {
            scope_issues.push(ManifestIssue {
                path: rel_tsconfig.clone(),
                message: String::from(
                    "`tsconfig.json` has an empty `files` array without `include` or `references`; `tsc` will check 0 files.",
                ),
            });
        }
        for entry in files {
            if !unit_dir.join(entry).is_file() {
                scope_issues.push(ManifestIssue {
                    path: rel_tsconfig.clone(),
                    message: format!(
                        "`tsconfig.json` `files` entry `{entry}` does not exist on disk."
                    ),
                });
            }
        }
    }

    if let Some(include) = &parsed.include {
        if include.is_empty() && parsed.files.as_ref().is_none_or(Vec::is_empty) && !has_references
        {
            scope_issues.push(ManifestIssue {
                path: rel_tsconfig,
                message: String::from(
                    "`tsconfig.json` has an empty `include` array; `tsc` will check 0 files.",
                ),
            });
            return;
        }
        let mut all_paths = Vec::new();
        collect_files(unit_dir, &is_ts_js_file, &mut all_paths);
        let rel_files: Vec<String> = all_paths
            .iter()
            .map(|p| rel_posix(unit_dir, p))
            .collect();
        for pattern in include {
            if !tsconfig_pattern_matches(pattern, &rel_files, unit_dir) {
                scope_issues.push(ManifestIssue {
                    path: rel_tsconfig.clone(),
                    message: format!(
                        "`tsconfig.json` `include` pattern `{pattern}` matches 0 files."
                    ),
                });
            }
        }
    }
}

fn scan_ts_packages(
    root: &Path,
    snapshot: &mut RepoSnapshot,
    discovered_dirs: &mut BTreeSet<String>,
) {
    let packages_dir = root.join("packages");
    if !packages_dir.is_dir() {
        return;
    }
    let mut manifests = Vec::new();
    collect_files(
        &packages_dir,
        &|p| p.file_name().and_then(|n| n.to_str()) == Some("package.json"),
        &mut manifests,
    );

    for manifest_path in manifests {
        let Ok(content) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(pkg) = serde_json::from_str::<PackageJson>(&content) else {
            continue;
        };
        let Some(pkg_dir) = manifest_path.parent() else {
            continue;
        };
        let manifest_rel = rel_posix(root, &manifest_path);

        for dep_map in [
            &pkg.dependencies,
            &pkg.dev_dependencies,
            &pkg.peer_dependencies,
            &pkg.optional_dependencies,
        ] {
            collect_npm_external_paths(
                root,
                pkg_dir,
                &manifest_rel,
                dep_map,
                &mut snapshot.external_path_deps,
            );
        }
        for prod in pkg.dependencies.keys() {
            if pkg.dev_dependencies.contains_key(prod) {
                snapshot.metadata_issues.push(ManifestIssue {
                    path: manifest_rel.clone(),
                    message: format!(
                        "Dependency \"{prod}\" is declared in both `dependencies` and `devDependencies`."
                    ),
                });
            }
        }

        let name = pkg.name.unwrap_or_else(|| {
            pkg_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_owned()
        });
        let arch = parse_json_arch_meta(pkg.arch, &manifest_rel, &mut snapshot.metadata_issues);
        let role = parse_role_checked(
            arch.as_ref().and_then(|a| a.role.as_deref()),
            &manifest_rel,
            &mut snapshot.metadata_issues,
        );
        discovered_dirs.insert(rel_posix(root, pkg_dir));

        let mut prod_deps: Vec<String> = pkg.dependencies.keys().cloned().collect();
        for peer in pkg.peer_dependencies.keys() {
            if !prod_deps.contains(peer) {
                prod_deps.push(peer.clone());
            }
        }

        let src_dir = pkg_dir.join("src");
        let mut src_test_files = Vec::new();
        let mut test_paths = Vec::new();
        collect_files(&src_dir, &is_ts_test_file, &mut test_paths);
        for p in test_paths {
            src_test_files.push(rel_posix(root, &p));
        }

        let has_tsconfig = pkg_dir.join("tsconfig.json").is_file();
        if has_tsconfig {
            validate_tsconfig(root, pkg_dir, &mut snapshot.scope_issues);
        }

        snapshot.units.push(Unit {
            name,
            manifest_path: manifest_rel,
            kind: UnitKind::TypeScriptPackage { has_tsconfig },
            role,
            context: arch.and_then(|a| a.context),
            prod_deps,
            src_test_files,
        });
    }
}

fn scan_root_package_json_paths(root: &Path, snapshot: &mut RepoSnapshot) {
    let root_pkg = root.join("package.json");
    let Ok(content) = fs::read_to_string(&root_pkg) else {
        return;
    };
    let Ok(pkg) = serde_json::from_str::<PackageJson>(&content) else {
        return;
    };
    for dep_map in [
        &pkg.dependencies,
        &pkg.dev_dependencies,
        &pkg.peer_dependencies,
        &pkg.optional_dependencies,
    ] {
        collect_npm_external_paths(
            root,
            root,
            "package.json",
            dep_map,
            &mut snapshot.external_path_deps,
        );
    }
    for prod in pkg.dependencies.keys() {
        if pkg.dev_dependencies.contains_key(prod) {
            snapshot.metadata_issues.push(ManifestIssue {
                path: String::from("package.json"),
                message: format!(
                    "Dependency \"{prod}\" is declared in both `dependencies` and `devDependencies`."
                ),
            });
        }
    }
}

fn infer_language_from_path(root: &Path, unit_dir: &Path, files: &[String]) -> Option<Language> {
    if unit_dir.join("Cargo.toml").exists() {
        return Some(Language::Rust);
    }
    if unit_dir.join("package.json").exists() {
        return Some(Language::TypeScript);
    }
    for f in files {
        let p = root.join(f);
        if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            return Some(Language::Rust);
        }
        if is_ts_js_file(&p) {
            return Some(Language::TypeScript);
        }
    }
    None
}

fn scan_arch_toml(
    root: &Path,
    parsed: Option<ArchTomlFile>,
    snapshot: &mut RepoSnapshot,
    discovered_dirs: &BTreeSet<String>,
) {
    let Some(parsed) = parsed else {
        return;
    };

    let mut validated_ts_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut tier0_covered: BTreeMap<(PathBuf, Language), BTreeSet<String>> = BTreeMap::new();

    for spec in parsed.unit {
        let unit_dir = if spec.path == "." {
            root.to_path_buf()
        } else {
            root.join(&spec.path)
        };
        let dir_rel = spec.path.trim_matches('/').to_owned();
        let is_tier0_file_unit = !spec.files.is_empty();

        if !is_tier0_file_unit && discovered_dirs.contains(&dir_rel) {
            continue;
        }

        let language = match spec.language.as_deref() {
            Some(raw_lang) => {
                let parsed_lang = Language::parse(raw_lang);
                if parsed_lang.is_none() {
                    snapshot.metadata_issues.push(ManifestIssue {
                        path: String::from("foundations/arch.toml"),
                        message: format!(
                            "Invalid language `{raw_lang}` for unit `{}` (expected rust|typescript).",
                            spec.name
                        ),
                    });
                }
                parsed_lang
            }
            None => infer_language_from_path(root, &unit_dir, &spec.files),
        };
        let Some(language) = language else {
            continue;
        };

        let role = parse_role_checked(
            spec.role.as_deref(),
            "foundations/arch.toml",
            &mut snapshot.metadata_issues,
        );

        let kind = if is_tier0_file_unit {
            let covered = tier0_covered
                .entry((unit_dir.clone(), language))
                .or_default();
            for rel in &spec.files {
                let target = unit_dir.join(rel);
                if !target.exists() {
                    snapshot.metadata_issues.push(ManifestIssue {
                        path: String::from("foundations/arch.toml"),
                        message: format!(
                            "Declared file or directory `{rel}` in unit `{}` does not exist.",
                            spec.name
                        ),
                    });
                } else if target.is_dir() {
                    let mut nested = Vec::new();
                    match language {
                        Language::TypeScript => collect_files(&target, &is_ts_source_file, &mut nested),
                        Language::Rust => collect_files(&target, &is_rust_source_file, &mut nested),
                    }
                    for p in nested {
                        covered.insert(rel_posix(&unit_dir, &p));
                    }
                } else {
                    covered.insert(rel_posix(&unit_dir, &target));
                }
            }
            UnitKind::Tier0File { language }
        } else {
            match language {
                Language::Rust => UnitKind::RustCrate {
                    has_workspace_lints: true,
                },
                Language::TypeScript => UnitKind::TypeScriptPackage { has_tsconfig: true },
            }
        };

        if language == Language::TypeScript && validated_ts_dirs.insert(unit_dir.clone()) {
            validate_tsconfig(root, &unit_dir, &mut snapshot.scope_issues);
        }

        let mut src_test_files = Vec::new();
        if !is_tier0_file_unit {
            let src_dir = unit_dir.join("src");
            let mut test_paths = Vec::new();
            match language {
                Language::Rust => collect_files(&src_dir, &is_rust_test_file, &mut test_paths),
                Language::TypeScript => collect_files(&src_dir, &is_ts_test_file, &mut test_paths),
            }
            for p in test_paths {
                src_test_files.push(rel_posix(root, &p));
            }
        }

        snapshot.units.push(Unit {
            name: spec.name,
            manifest_path: String::from("foundations/arch.toml"),
            kind,
            role,
            context: spec.context,
            prod_deps: spec.prod_deps,
            src_test_files,
        });
    }

    for ((unit_dir, language), covered) in tier0_covered {
        let mut actual_files = Vec::new();
        match language {
            Language::TypeScript => {
                collect_tier0_source_files(&unit_dir, &is_ts_source_file, &mut actual_files);
            }
            Language::Rust => {
                collect_tier0_source_files(&unit_dir, &is_rust_source_file, &mut actual_files);
            }
        }
        for p in actual_files {
            let rel_in_unit = rel_posix(&unit_dir, &p);
            if !covered.contains(&rel_in_unit) {
                let rel_in_repo = rel_posix(root, &p);
                snapshot.metadata_issues.push(ManifestIssue {
                    path: String::from("foundations/arch.toml"),
                    message: format!(
                        "Source file `{rel_in_repo}` is not assigned to any unit in `foundations/arch.toml`."
                    ),
                });
            }
        }
    }
}
