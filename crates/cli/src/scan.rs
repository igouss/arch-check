use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use arch_check_core::ir::{
    AmbientAuthority, BloodConfig, ConfinedRule, EntryExports, Language, MarkdownDoc, RepoSnapshot,
    Role, TestCoverRef, Unit,
};
use serde::Deserialize;

use crate::extract::blood::{parse_package_manifest, parse_workspace_members};
use crate::extract::external::ExternalExtractor;
use crate::extract::{self, FileAnalysis};

const IGNORED_DIRS: &[&str] = &[".git", "target", "node_modules", "dist", "repos"];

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

fn collect_existing_paths(root: &Path, dir: &Path, out: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && is_ignored_dir_name(name)
        {
            continue;
        }
        let rel = rel_posix(root, &path);
        out.insert(rel);
        if path.is_dir() {
            collect_existing_paths(root, &path, out);
        }
    }
}

#[derive(Deserialize, Default)]
struct AmbientFile {
    #[serde(default)]
    authority: Vec<AmbientAuthority>,
}

#[derive(Deserialize, Default)]
struct ConfinedFile {
    #[serde(default)]
    confined: Vec<ConfinedRule>,
}

#[derive(Deserialize, Default)]
struct ExtractorsFile {
    #[serde(default)]
    extractor: Vec<ExternalExtractor>,
}

#[derive(Deserialize, Default)]
struct ArchTomlFile {
    #[serde(default)]
    unit: Vec<ArchTomlUnit>,
}

#[derive(Deserialize)]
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
    port: Option<String>,
    #[serde(default)]
    calls: Option<String>,
    #[serde(default)]
    contexts: Vec<String>,
    #[serde(default)]
    ffi_adr: Option<String>,
    #[serde(default)]
    max_pub_items: Option<usize>,
    #[serde(default)]
    prod_deps: Vec<String>,
    #[serde(default)]
    dev_deps: Vec<String>,
    #[serde(default)]
    caps: Vec<String>,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    entry: Vec<String>,
}

fn default_dot() -> String {
    String::from(".")
}

#[derive(Deserialize, Default)]
struct CargoWorkspace {
    #[serde(default)]
    members: Vec<String>,
}

#[derive(Deserialize, Default)]
struct CargoManifest {
    workspace: Option<CargoWorkspace>,
    package: Option<CargoPackage>,
    lints: Option<CargoLints>,
    #[serde(default)]
    dependencies: BTreeMap<String, toml::Value>,
    #[serde(default, rename = "dev-dependencies")]
    dev_dependencies: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize, Default)]
struct CargoPackage {
    name: Option<String>,
    metadata: Option<CargoMetadata>,
}

#[derive(Deserialize, Default)]
struct CargoMetadata {
    arch: Option<ArchMetaToml>,
}

#[derive(Deserialize, Default)]
struct ArchMetaToml {
    role: Option<String>,
    context: Option<String>,
    port: Option<String>,
    calls: Option<String>,
    #[serde(default)]
    contexts: Vec<String>,
    ffi_adr: Option<String>,
    no_std: Option<bool>,
    max_pub_items: Option<usize>,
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
    arch: Option<ArchMetaJson>,
    #[serde(default)]
    dependencies: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "peerDependencies")]
    peer_dependencies: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "devDependencies")]
    dev_dependencies: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
struct ArchMetaJson {
    role: Option<String>,
    context: Option<String>,
    port: Option<String>,
    calls: Option<String>,
    #[serde(default)]
    contexts: Vec<String>,
    #[serde(alias = "ffiAdr")]
    ffi_adr: Option<String>,
    #[serde(rename = "maxExports")]
    max_exports: Option<usize>,
    max_pub_items: Option<usize>,
}

pub fn load_ambient(root: &Path) -> Vec<AmbientAuthority> {
    let path = root.join("foundations/ambient.toml");
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    toml::from_str::<AmbientFile>(&content)
        .map(|f| f.authority)
        .unwrap_or_default()
}

fn load_confined(root: &Path) -> Vec<ConfinedRule> {
    let path = root.join("foundations/confined.toml");
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    toml::from_str::<ConfinedFile>(&content)
        .map(|f| f.confined)
        .unwrap_or_default()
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

fn load_external_extractors(root: &Path) -> Vec<ExternalExtractor> {
    let path = root.join("foundations/extractors.toml");
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    toml::from_str::<ExtractorsFile>(&content)
        .map(|f| f.extractor)
        .unwrap_or_default()
}

pub fn scan_repo(root: &Path) -> RepoSnapshot {
    let external_extractors = load_external_extractors(root);
    let mut snapshot = RepoSnapshot {
        domain_deps_allow: load_domain_deps(root),
        ambient_authorities: load_ambient(root),
        confined_rules: load_confined(root),
        ..RepoSnapshot::default()
    };

    collect_existing_paths(root, root, &mut snapshot.existing_paths);

    let mut discovered_dirs: BTreeSet<String> = BTreeSet::new();

    scan_rust_crates(root, &external_extractors, &mut snapshot.units, &mut discovered_dirs);
    scan_ts_packages(root, &external_extractors, &mut snapshot.units, &mut discovered_dirs);
    scan_arch_toml_and_blood(
        root,
        &external_extractors,
        &mut snapshot.units,
        &mut snapshot.blood_config,
        &mut discovered_dirs,
    );
    scan_markdown_docs(root, &mut snapshot.docs);
    scan_test_covers(root, &mut snapshot.test_covers);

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

fn collect_rust_manifests(root: &Path) -> Vec<PathBuf> {
    let mut manifests = BTreeSet::new();
    let root_cargo = root.join("Cargo.toml");
    let has_arch_toml = root.join("foundations/arch.toml").exists();

    if let Ok(content) = fs::read_to_string(&root_cargo)
        && let Ok(parsed) = toml::from_str::<CargoManifest>(&content)
    {
        if let Some(ws) = &parsed.workspace {
            for member in &ws.members {
                let trimmed = member.trim_matches('/');
                if let Some(prefix) = trimmed.strip_suffix("/*") {
                    let parent = if prefix.is_empty() {
                        root.to_path_buf()
                    } else {
                        root.join(prefix)
                    };
                    if let Ok(entries) = fs::read_dir(&parent) {
                        for entry in entries.flatten() {
                            let candidate = entry.path().join("Cargo.toml");
                            if candidate.is_file() {
                                manifests.insert(candidate);
                            }
                        }
                    }
                } else {
                    let candidate = if trimmed.is_empty() || trimmed == "." {
                        root_cargo.clone()
                    } else {
                        root.join(trimmed).join("Cargo.toml")
                    };
                    if candidate.is_file() {
                        manifests.insert(candidate);
                    }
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

fn scan_rust_crates(
    root: &Path,
    external_extractors: &[ExternalExtractor],
    units: &mut Vec<Unit>,
    discovered_dirs: &mut BTreeSet<String>,
) {
    let manifests = collect_rust_manifests(root);
    if manifests.is_empty() {
        return;
    }

    for manifest_path in manifests {
        let Ok(content) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let parsed: CargoManifest = toml::from_str(&content).unwrap_or_default();
        let Some(pkg) = parsed.package else {
            continue;
        };
        let Some(crate_dir) = manifest_path.parent() else {
            continue;
        };
        let name = pkg.name.unwrap_or_else(|| {
            crate_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_owned()
        });
        let arch = pkg.metadata.and_then(|m| m.arch);
        let raw_role = arch.as_ref().and_then(|a| a.role.clone());
        let role = raw_role.as_deref().and_then(Role::parse);
        let dir_rel = rel_posix(root, crate_dir);
        discovered_dirs.insert(dir_rel.clone());

        let clippy_path = crate_dir.join("clippy.toml");
        let clippy_toml_content = fs::read_to_string(&clippy_path).ok();

        let src_dir = crate_dir.join("src");
        let lib_rs = src_dir.join("lib.rs");
        let mut rs_files = Vec::new();
        collect_files(
            &src_dir,
            &|p| p.extension().and_then(|e| e.to_str()) == Some("rs"),
            &mut rs_files,
        );

        let mut facts = Vec::new();
        let mut entry_exports = Vec::new();
        let mut src_test_files = Vec::new();
        let mut has_no_std = None;
        let mut has_extern_std = false;

        for rs in rs_files {
            let rel = rel_posix(root, &rs);
            if let Some(fname) = rs.file_name().and_then(|n| n.to_str())
                && (fname.ends_with("_test.rs") || fname.ends_with("_tests.rs") || fname == "tests.rs")
            {
                src_test_files.push(rel.clone());
            }
            let Ok(src) = fs::read_to_string(&rs) else {
                continue;
            };
            let is_lib = rs == lib_rs;
            let analysis =
                extract::analyze_source(&Language::Rust, &rel, &src, is_lib, external_extractors);
            if is_lib {
                has_no_std = Some(analysis.has_no_std);
                has_extern_std = analysis.has_extern_std;
                entry_exports.push(EntryExports {
                    path: rel.clone(),
                    count: analysis.export_count,
                });
            }
            facts.extend(analysis.facts);
        }

        units.push(Unit {
            name,
            manifest_path: rel_posix(root, &manifest_path),
            dir_path: dir_rel,
            language: Language::Rust,
            role,
            raw_role,
            context: arch.as_ref().and_then(|a| a.context.clone()),
            port: arch.as_ref().and_then(|a| a.port.clone()),
            calls: arch.as_ref().and_then(|a| a.calls.clone()),
            contexts: arch.as_ref().map(|a| a.contexts.clone()).unwrap_or_default(),
            ffi_adr: arch.as_ref().and_then(|a| a.ffi_adr.clone()),
            max_pub_items: arch.as_ref().and_then(|a| a.max_pub_items),
            prod_deps: resolve_cargo_dep_names(&parsed.dependencies),
            dev_deps: resolve_cargo_dep_names(&parsed.dev_dependencies),
            caps: Vec::new(),
            is_tier0_file_unit: false,
            has_workspace_lints: parsed
                .lints
                .is_some_and(|l| l.workspace || l.rust.is_some()),
            has_tsconfig: false,
            require_no_std: arch.as_ref().and_then(|a| a.no_std).unwrap_or(true),
            has_no_std,
            has_extern_std,
            lib_path: lib_rs.exists().then(|| rel_posix(root, &lib_rs)),
            clippy_toml_path: Some(rel_posix(root, &clippy_path)),
            clippy_toml_content,
            entry_exports,
            src_test_files,
            facts,
        });
    }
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

fn is_ts_entry_file(src_dir: &Path, path: &Path) -> bool {
    if path.parent() != Some(src_dir) {
        return false;
    }
    matches!(
        path.file_name().and_then(|n| n.to_str()),
        Some("index.ts" | "index.tsx" | "index.mts" | "index.js" | "index.mjs")
    )
}

fn scan_ts_packages(
    root: &Path,
    external_extractors: &[ExternalExtractor],
    units: &mut Vec<Unit>,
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
        let name = pkg.name.unwrap_or_else(|| {
            pkg_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_owned()
        });
        let raw_role = pkg.arch.as_ref().and_then(|a| a.role.clone());
        let role = raw_role.as_deref().and_then(Role::parse);
        let dir_rel = rel_posix(root, pkg_dir);
        discovered_dirs.insert(dir_rel.clone());

        let mut prod_deps: Vec<String> = pkg.dependencies.keys().cloned().collect();
        for peer in pkg.peer_dependencies.keys() {
            if !prod_deps.contains(peer) {
                prod_deps.push(peer.clone());
            }
        }

        let src_dir = pkg_dir.join("src");
        let mut src_files = Vec::new();
        collect_files(&src_dir, &is_ts_js_file, &mut src_files);

        let mut facts = Vec::new();
        let mut entry_exports = Vec::new();
        let mut src_test_files = Vec::new();

        for file in src_files {
            let rel = rel_posix(root, &file);
            if is_ts_test_file(&file) {
                src_test_files.push(rel.clone());
            }
            let Ok(src) = fs::read_to_string(&file) else {
                continue;
            };
            let is_entry = is_ts_entry_file(&src_dir, &file);
            let analysis = extract::analyze_source(
                &Language::TypeScript,
                &rel,
                &src,
                is_entry,
                external_extractors,
            );
            if is_entry {
                entry_exports.push(EntryExports {
                    path: rel.clone(),
                    count: analysis.export_count,
                });
            }
            facts.extend(analysis.facts);
        }

        units.push(Unit {
            name,
            manifest_path: rel_posix(root, &manifest_path),
            dir_path: dir_rel,
            language: Language::TypeScript,
            role,
            raw_role,
            context: pkg.arch.as_ref().and_then(|a| a.context.clone()),
            port: pkg.arch.as_ref().and_then(|a| a.port.clone()),
            calls: pkg.arch.as_ref().and_then(|a| a.calls.clone()),
            contexts: pkg.arch.as_ref().map(|a| a.contexts.clone()).unwrap_or_default(),
            ffi_adr: pkg.arch.as_ref().and_then(|a| a.ffi_adr.clone()),
            max_pub_items: pkg
                .arch
                .as_ref()
                .and_then(|a| a.max_exports.or(a.max_pub_items)),
            prod_deps,
            dev_deps: pkg.dev_dependencies.keys().cloned().collect(),
            caps: Vec::new(),
            is_tier0_file_unit: false,
            has_workspace_lints: false,
            has_tsconfig: pkg_dir.join("tsconfig.json").exists(),
            require_no_std: false,
            has_no_std: None,
            has_extern_std: false,
            lib_path: None,
            clippy_toml_path: None,
            clippy_toml_content: None,
            entry_exports,
            src_test_files,
            facts,
        });
    }
}

fn infer_language_from_path(root: &Path, unit_dir: &Path, files: &[String]) -> Language {
    if unit_dir.join("package.blood").exists() {
        return Language::Blood;
    }
    if unit_dir.join("Cargo.toml").exists() {
        return Language::Rust;
    }
    if unit_dir.join("package.json").exists() {
        return Language::TypeScript;
    }
    for f in files {
        let p = root.join(f);
        if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            return Language::Rust;
        }
        if p.extension().and_then(|e| e.to_str()) == Some("blood") {
            return Language::Blood;
        }
        if is_ts_js_file(&p) {
            return Language::TypeScript;
        }
    }
    Language::Custom(String::from("generic"))
}

fn matches_lang_extension(lang: &Language, path: &Path, ext_list: &[ExternalExtractor]) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    match lang {
        Language::Rust => ext == "rs",
        Language::TypeScript => is_ts_js_file(path),
        Language::Blood => ext == "blood",
        Language::Custom(name) => ext_list
            .iter()
            .find(|e| e.language.eq_ignore_ascii_case(name))
            .is_some_and(|e| e.extensions.iter().any(|x| x == ext)),
    }
}

fn scan_arch_toml_and_blood(
    root: &Path,
    external_extractors: &[ExternalExtractor],
    units: &mut Vec<Unit>,
    blood_config: &mut BloodConfig,
    discovered_dirs: &mut BTreeSet<String>,
) {
    let workspace_blood = root.join("workspace.blood");
    let arch_toml_path = root.join("foundations/arch.toml");
    let arch_toml_raw = fs::read_to_string(&arch_toml_path).ok();

    if workspace_blood.exists() {
        blood_config.present = true;
        blood_config.has_arch_toml = arch_toml_raw.is_some();
        blood_config.arch_toml_empty = arch_toml_raw
            .as_deref()
            .is_none_or(|s| s.trim().is_empty());
        let lint_path = root.join("blood-lint.json");
        if let Ok(lint_raw) = fs::read_to_string(&lint_path) {
            blood_config.has_blood_lint_json = true;
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&lint_raw) {
                blood_config.blood_lint_lexicon_enabled =
                    val.get("lexicon").and_then(serde_json::Value::as_bool) == Some(true);
            }
        }
    }

    let mut arch_registered_paths: BTreeSet<String> = BTreeSet::new();
    let mut tier0_file_to_unit: BTreeMap<String, String> = BTreeMap::new();
    let mut tier0_imports: Vec<(usize, String, Vec<String>)> = Vec::new();

    if let Some(raw) = arch_toml_raw {
        let parsed: ArchTomlFile = toml::from_str(&raw).unwrap_or_default();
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
            arch_registered_paths.insert(dir_rel.clone());

            let language = match &spec.language {
                Some(raw_lang) => Language::parse(raw_lang),
                None => infer_language_from_path(root, &unit_dir, &spec.files),
            };
            let role = spec.role.as_deref().and_then(Role::parse);

            let mut prod_deps = spec.prod_deps;
            let mut dev_deps = spec.dev_deps;
            let mut caps = spec.caps;
            let mut manifest_path = String::from("foundations/arch.toml");

            if language == Language::Blood {
                let pkg_blood = unit_dir.join("package.blood");
                if let Ok(pkg_text) = fs::read_to_string(&pkg_blood) {
                    manifest_path = rel_posix(root, &pkg_blood);
                    let parsed_pkg = parse_package_manifest(&pkg_text);
                    caps = parsed_pkg.caps;
                    for d in parsed_pkg.prod_deps {
                        if !prod_deps.contains(&d) {
                            prod_deps.push(d);
                        }
                    }
                    for d in parsed_pkg.dev_deps {
                        if !dev_deps.contains(&d) {
                            dev_deps.push(d);
                        }
                    }
                }
            }

            let mut facts = Vec::new();
            let mut entry_exports = Vec::new();
            let mut src_test_files = Vec::new();
            let mut has_no_std = None;
            let mut has_extern_std = false;
            let unit_idx = units.len();

            if is_tier0_file_unit {
                let entry_set: BTreeSet<String> = spec.entry.iter().cloned().collect();
                for rel_file in &spec.files {
                    let full = unit_dir.join(rel_file);
                    let mut target_files = Vec::new();
                    if full.is_dir() {
                        collect_files(
                            &full,
                            &|p| matches_lang_extension(&language, p, external_extractors),
                            &mut target_files,
                        );
                    } else if full.is_file() {
                        target_files.push(full);
                    }
                    for f in target_files {
                        let rel = rel_posix(root, &f);
                        tier0_file_to_unit.insert(rel.clone(), spec.name.clone());
                        let Ok(src) = fs::read_to_string(&f) else {
                            continue;
                        };
                        let is_entry = entry_set.contains(rel_file)
                            || entry_set.contains(&rel)
                            || (entry_set.is_empty() && spec.files.len() == 1);
                        let analysis: FileAnalysis = extract::analyze_source(
                            &language,
                            &rel,
                            &src,
                            is_entry,
                            external_extractors,
                        );
                        if !analysis.local_imports.is_empty() {
                            tier0_imports.push((unit_idx, rel.clone(), analysis.local_imports));
                        }
                        if is_entry {
                            entry_exports.push(EntryExports {
                                path: rel.clone(),
                                count: analysis.export_count,
                            });
                        }
                        facts.extend(analysis.facts);
                    }
                }
            } else {
                let src_dir = unit_dir.join("src");
                let mut src_files = Vec::new();
                collect_files(
                    &src_dir,
                    &|p| matches_lang_extension(&language, p, external_extractors),
                    &mut src_files,
                );
                for f in src_files {
                    let rel = rel_posix(root, &f);
                    if let Some(fname) = f.file_name().and_then(|n| n.to_str())
                        && (fname.ends_with("_tests.blood")
                            || fname.ends_with("_spec.blood")
                            || fname.ends_with("_test.rs")
                            || is_ts_test_file(&f))
                    {
                        src_test_files.push(rel.clone());
                    }
                    let Ok(src) = fs::read_to_string(&f) else {
                        continue;
                    };
                    let is_entry = match language {
                        Language::Blood => f == src_dir.join("lib.blood"),
                        Language::Rust => f == src_dir.join("lib.rs"),
                        Language::TypeScript => is_ts_entry_file(&src_dir, &f),
                        Language::Custom(_) => spec.entry.iter().any(|e| rel.ends_with(e)),
                    };
                    let analysis = extract::analyze_source(
                        &language,
                        &rel,
                        &src,
                        is_entry,
                        external_extractors,
                    );
                    if language == Language::Rust && is_entry {
                        has_no_std = Some(analysis.has_no_std);
                        has_extern_std = analysis.has_extern_std;
                    }
                    if is_entry {
                        entry_exports.push(EntryExports {
                            path: rel.clone(),
                            count: analysis.export_count,
                        });
                    }
                    facts.extend(analysis.facts);
                }
            }

            units.push(Unit {
                name: spec.name,
                manifest_path,
                dir_path: dir_rel,
                language,
                role,
                raw_role: spec.role,
                context: spec.context,
                port: spec.port,
                calls: spec.calls,
                contexts: spec.contexts,
                ffi_adr: spec.ffi_adr,
                max_pub_items: spec.max_pub_items,
                prod_deps,
                dev_deps,
                caps,
                is_tier0_file_unit,
                has_workspace_lints: true,
                has_tsconfig: true,
                require_no_std: true,
                has_no_std,
                has_extern_std,
                lib_path: None,
                clippy_toml_path: None,
                clippy_toml_content: None,
                entry_exports,
                src_test_files,
                facts,
            });
        }
    }

    // Resolve relative/local imports between Tier-0 file units so F4.1 enforces role boundaries.
    for (unit_idx, from_rel, imports) in tier0_imports {
        let from_unit_name = units[unit_idx].name.clone();
        for imp in imports {
            if let Some(target_unit) = resolve_tier0_import(&from_rel, &imp, &tier0_file_to_unit)
                && target_unit != from_unit_name
                && !units[unit_idx].prod_deps.contains(&target_unit)
            {
                units[unit_idx].prod_deps.push(target_unit);
            }
        }
    }

    // Any Blood workspace member missing from foundations/arch.toml triggers F1.5.
    if let Ok(ws_text) = fs::read_to_string(&workspace_blood) {
        for member in parse_workspace_members(&ws_text) {
            let norm = member.trim_matches('/').to_owned();
            if arch_registered_paths.contains(&norm) || discovered_dirs.contains(&norm) {
                continue;
            }
            let pkg_dir = root.join(&norm);
            let pkg_blood = pkg_dir.join("package.blood");
            let parsed_pkg = fs::read_to_string(&pkg_blood)
                .map(|s| parse_package_manifest(&s))
                .unwrap_or_default();
            let name = parsed_pkg.name.unwrap_or_else(|| norm.clone());
            units.push(Unit {
                name,
                manifest_path: if pkg_blood.exists() {
                    rel_posix(root, &pkg_blood)
                } else {
                    String::from("workspace.blood")
                },
                dir_path: norm,
                language: Language::Blood,
                role: None,
                raw_role: None,
                context: None,
                port: None,
                calls: None,
                contexts: Vec::new(),
                ffi_adr: None,
                max_pub_items: None,
                prod_deps: parsed_pkg.prod_deps,
                dev_deps: parsed_pkg.dev_deps,
                caps: parsed_pkg.caps,
                is_tier0_file_unit: false,
                has_workspace_lints: false,
                has_tsconfig: false,
                require_no_std: false,
                has_no_std: None,
                has_extern_std: false,
                lib_path: None,
                clippy_toml_path: None,
                clippy_toml_content: None,
                entry_exports: Vec::new(),
                src_test_files: Vec::new(),
                facts: Vec::new(),
            });
        }
    }
}

fn normalize_joined(base_dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if !base_dir.is_empty() && base_dir != "." {
        for seg in base_dir.split('/') {
            if !seg.is_empty() && seg != "." {
                parts.push(seg);
            }
        }
    }
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop()?;
        } else {
            parts.push(seg);
        }
    }
    Some(parts.join("/"))
}

fn resolve_tier0_import(
    from_rel: &str,
    imp: &str,
    file_to_unit: &BTreeMap<String, String>,
) -> Option<String> {
    let base_dir = match from_rel.rsplit_once('/') {
        Some((dir, _)) => dir,
        None => "",
    };

    if imp.starts_with("./") || imp.starts_with("../") {
        let norm = normalize_joined(base_dir, imp)?;
        if let Some(unit) = file_to_unit.get(&norm) {
            return Some(unit.clone());
        }
        // Handle TypeScript ESM imports written with `.js` / `.mjs` pointing at `.ts` / `.tsx` / `.mts`
        if let Some(stem) = norm
            .strip_suffix(".js")
            .or_else(|| norm.strip_suffix(".mjs"))
            .or_else(|| norm.strip_suffix(".cjs"))
        {
            for ext in [".ts", ".tsx", ".mts", ".cts"] {
                let candidate = format!("{stem}{ext}");
                if let Some(unit) = file_to_unit.get(&candidate) {
                    return Some(unit.clone());
                }
            }
        }
        for suffix in [
            ".ts",
            ".tsx",
            ".mts",
            ".js",
            ".mjs",
            "/index.ts",
            "/index.tsx",
            "/index.js",
            ".rs",
            "/mod.rs",
        ] {
            let candidate = format!("{norm}{suffix}");
            if let Some(unit) = file_to_unit.get(&candidate) {
                return Some(unit.clone());
            }
        }
        return None;
    }

    if let Some(rest) = imp.strip_prefix("crate::") {
        let module = rest.split("::").next().unwrap_or("");
        if !module.is_empty() {
            for candidate in [
                format!("src/{module}.rs"),
                format!("src/{module}/mod.rs"),
                format!("{module}.rs"),
            ] {
                if let Some(unit) = file_to_unit.get(&candidate) {
                    return Some(unit.clone());
                }
            }
        }
    } else if let Some(rest) = imp.strip_prefix("super::") {
        let module = rest.split("::").next().unwrap_or("");
        if !module.is_empty() {
            for rel in [format!("{module}.rs"), format!("{module}/mod.rs")] {
                if let Some(norm) = normalize_joined(base_dir, &rel)
                    && let Some(unit) = file_to_unit.get(&norm)
                {
                    return Some(unit.clone());
                }
            }
        }
    }

    None
}

fn is_adr_filename(rel: &str) -> bool {
    let Some(name) = rel.strip_prefix("docs/adr/") else {
        return false;
    };
    if name.contains('/') || !name.ends_with(".md") {
        return false;
    }
    let Some(rest) = name.strip_prefix('D') else {
        return false;
    };
    let mut digits = 0usize;
    for b in rest.bytes() {
        if b.is_ascii_digit() {
            digits += 1;
        } else {
            return digits > 0 && b == b'-';
        }
    }
    false
}

fn scan_markdown_docs(root: &Path, out: &mut Vec<MarkdownDoc>) {
    let mut md_files = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        let mut root_mds: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("md"))
            .collect();
        root_mds.sort();
        md_files.extend(root_mds);
    }
    for sub in ["docs", "spec", "profiles", "modules", "prompts", "skills"] {
        let dir = root.join(sub);
        if dir.is_dir() {
            collect_files(
                &dir,
                &|p| p.extension().and_then(|e| e.to_str()) == Some("md"),
                &mut md_files,
            );
        }
    }

    for md in md_files {
        let Ok(content) = fs::read_to_string(&md) else {
            continue;
        };
        let rel = rel_posix(root, &md);
        let is_adr = is_adr_filename(&rel);
        let is_spec_readme = rel == "spec/README.md";
        let is_architecture_md = rel == "ARCHITECTURE.md";
        out.push(MarkdownDoc {
            path: rel,
            content,
            is_adr,
            is_spec_readme,
            is_architecture_md,
        });
    }
}

fn is_spec_cover_token(token: &str) -> bool {
    if let Some(rest) = token.strip_prefix('P') {
        return !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    }
    let Some((prefix, num)) = token.rsplit_once('-') else {
        return false;
    };
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if let Some(area) = prefix.strip_prefix("INV-") {
        return !area.is_empty() && area.bytes().all(|b| b.is_ascii_uppercase() || b == b'-');
    }
    prefix.len() >= 2 && prefix.bytes().all(|b| b.is_ascii_uppercase())
}

fn is_test_source_path(rel: &str) -> bool {
    if rel.starts_with("tests/fixtures/") || rel.starts_with("test/fixtures/") {
        return false;
    }
    let in_test_dir = rel.starts_with("tests/")
        || rel.starts_with("test/")
        || rel.contains("/tests/")
        || rel.contains("/test/");
    if !in_test_dir {
        return false;
    }
    matches!(
        Path::new(rel).extension().and_then(|e| e.to_str()),
        Some("rs" | "ts" | "tsx" | "mts" | "js" | "mjs" | "blood" | "py" | "go")
    )
}

fn scan_test_covers(root: &Path, out: &mut Vec<TestCoverRef>) {
    let mut files = Vec::new();
    collect_files(
        root,
        &|p| {
            let rel = rel_posix(root, p);
            is_test_source_path(&rel)
        },
        &mut files,
    );

    for path in files {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let rel = rel_posix(root, &path);
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if !(trimmed.starts_with("//")
                || trimmed.starts_with("/*")
                || trimmed.starts_with('*')
                || trimmed.starts_with('#'))
            {
                continue;
            }
            let Some(pos) = trimmed.find("covers:") else {
                continue;
            };
            let rest = &trimmed[pos + "covers:".len()..];
            let scope = rest.split("*/").next().unwrap_or(rest);
            for tok in scope.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                if is_spec_cover_token(tok) {
                    out.push(TestCoverRef {
                        path: rel.clone(),
                        line: idx + 1,
                        id: tok.to_owned(),
                    });
                }
            }
        }
    }
}
