use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use arch_check_core::ir::{FactKind, Language, RepoSnapshot, Role, SourceFact, Unit};
use serde::Deserialize;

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

#[derive(Deserialize, Default)]
struct ArchTomlFile {
    #[serde(default)]
    lints: BTreeMap<String, String>,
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
    ffi_adr: Option<String>,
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
}

#[derive(Deserialize, Default)]
struct CargoManifest {
    workspace: Option<CargoWorkspace>,
    package: Option<CargoPackage>,
    lints: Option<CargoLints>,
    #[serde(default)]
    dependencies: BTreeMap<String, toml::Value>,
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
    ffi_adr: Option<String>,
    no_std: Option<bool>,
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
}

#[derive(Deserialize, Default)]
struct ArchMetaJson {
    role: Option<String>,
    context: Option<String>,
    #[serde(alias = "ffiAdr")]
    ffi_adr: Option<String>,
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

fn load_lint_config(root: &Path) -> arch_check_core::LintConfig {
    let mut cfg = arch_check_core::LintConfig::default();
    let path = root.join("foundations/arch.toml");
    let Ok(content) = fs::read_to_string(path) else {
        return cfg;
    };
    let Ok(parsed) = toml::from_str::<ArchTomlFile>(&content) else {
        return cfg;
    };
    let mut groups = Vec::new();
    let mut singles = Vec::new();
    for (target, raw_level) in &parsed.lints {
        let Some(level) = arch_check_core::LintLevel::parse(raw_level) else {
            continue;
        };
        let norm = target.trim().strip_prefix("arch::").unwrap_or(target.trim());
        if norm == "all" || norm == "warnings" {
            let _ = cfg.apply(target, level);
        } else if arch_check_core::rules::LintGroup::parse(norm).is_some() {
            groups.push((target.as_str(), level));
        } else {
            singles.push((target.as_str(), level));
        }
    }
    for (target, level) in groups {
        let _ = cfg.apply(target, level);
    }
    for (target, level) in singles {
        let _ = cfg.apply(target, level);
    }
    cfg
}

pub fn scan_repo(root: &Path) -> RepoSnapshot {
    let mut snapshot = RepoSnapshot {
        domain_deps_allow: load_domain_deps(root),
        lint_config: load_lint_config(root),
        ..RepoSnapshot::default()
    };

    let mut discovered_dirs: BTreeSet<String> = BTreeSet::new();
    let mut scanned_unit_files: BTreeSet<String> = BTreeSet::new();

    scan_rust_crates(
        root,
        &mut snapshot.units,
        &mut discovered_dirs,
        &mut scanned_unit_files,
    );
    scan_ts_packages(
        root,
        &mut snapshot.units,
        &mut discovered_dirs,
        &mut scanned_unit_files,
    );
    scan_arch_toml(
        root,
        &mut snapshot.units,
        &discovered_dirs,
        &mut scanned_unit_files,
    );
    scan_test_files(root, &scanned_unit_files, &mut snapshot.test_facts);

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
    units: &mut Vec<Unit>,
    discovered_dirs: &mut BTreeSet<String>,
    scanned_unit_files: &mut BTreeSet<String>,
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
        let role = arch.as_ref().and_then(|a| a.role.as_deref()).and_then(Role::parse);
        discovered_dirs.insert(rel_posix(root, crate_dir));

        let src_dir = crate_dir.join("src");
        let lib_rs = src_dir.join("lib.rs");
        let mut rs_files = Vec::new();
        collect_files(
            &src_dir,
            &|p| p.extension().and_then(|e| e.to_str()) == Some("rs"),
            &mut rs_files,
        );

        let mut facts = Vec::new();
        let mut src_test_files = Vec::new();
        let mut has_no_std = None;
        let mut has_extern_std = false;
        let unit_is_test = role.is_some_and(Role::is_testing);

        for rs in rs_files {
            let rel = rel_posix(root, &rs);
            scanned_unit_files.insert(rel.clone());
            if let Some(fname) = rs.file_name().and_then(|n| n.to_str())
                && (fname.ends_with("_test.rs") || fname.ends_with("_tests.rs") || fname == "tests.rs")
            {
                src_test_files.push(rel.clone());
            }
            let Ok(src) = fs::read_to_string(&rs) else {
                continue;
            };
            let is_lib = rs == lib_rs;
            let analysis = extract::analyze_source(Language::Rust, &rel, &src, unit_is_test);
            if is_lib {
                has_no_std = Some(analysis.has_no_std);
                has_extern_std = analysis.has_extern_std;
            }
            facts.extend(analysis.facts);
        }

        units.push(Unit {
            name,
            manifest_path: rel_posix(root, &manifest_path),
            language: Language::Rust,
            role,
            context: arch.as_ref().and_then(|a| a.context.clone()),
            ffi_adr: arch.as_ref().and_then(|a| a.ffi_adr.clone()),
            prod_deps: resolve_cargo_dep_names(&parsed.dependencies),
            is_tier0_file_unit: false,
            has_workspace_lints: parsed
                .lints
                .is_some_and(|l| l.workspace || l.rust.is_some()),
            has_tsconfig: false,
            require_no_std: arch.as_ref().and_then(|a| a.no_std).unwrap_or(true),
            has_no_std,
            has_extern_std,
            lib_path: lib_rs.exists().then(|| rel_posix(root, &lib_rs)),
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

fn scan_ts_packages(
    root: &Path,
    units: &mut Vec<Unit>,
    discovered_dirs: &mut BTreeSet<String>,
    scanned_unit_files: &mut BTreeSet<String>,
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
        let role = pkg
            .arch
            .as_ref()
            .and_then(|a| a.role.as_deref())
            .and_then(Role::parse);
        discovered_dirs.insert(rel_posix(root, pkg_dir));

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
        let mut src_test_files = Vec::new();
        let unit_is_test = role.is_some_and(Role::is_testing);

        for file in src_files {
            let rel = rel_posix(root, &file);
            scanned_unit_files.insert(rel.clone());
            if is_ts_test_file(&file) {
                src_test_files.push(rel.clone());
            }
            let Ok(src) = fs::read_to_string(&file) else {
                continue;
            };
            let analysis = extract::analyze_source(
                Language::TypeScript,
                &rel,
                &src,
                unit_is_test || is_ts_test_file(&file),
            );
            facts.extend(analysis.facts);
        }

        units.push(Unit {
            name,
            manifest_path: rel_posix(root, &manifest_path),
            language: Language::TypeScript,
            role,
            context: pkg.arch.as_ref().and_then(|a| a.context.clone()),
            ffi_adr: pkg.arch.as_ref().and_then(|a| a.ffi_adr.clone()),
            prod_deps,
            is_tier0_file_unit: false,
            has_workspace_lints: false,
            has_tsconfig: pkg_dir.join("tsconfig.json").exists(),
            require_no_std: false,
            has_no_std: None,
            has_extern_std: false,
            lib_path: None,
            src_test_files,
            facts,
        });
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

fn matches_lang_extension(lang: Language, path: &Path) -> bool {
    match lang {
        Language::Rust => path.extension().and_then(|e| e.to_str()) == Some("rs"),
        Language::TypeScript => is_ts_js_file(path),
    }
}

fn scan_arch_toml(
    root: &Path,
    units: &mut Vec<Unit>,
    discovered_dirs: &BTreeSet<String>,
    scanned_unit_files: &mut BTreeSet<String>,
) {
    let arch_toml_path = root.join("foundations/arch.toml");
    let Ok(raw) = fs::read_to_string(&arch_toml_path) else {
        return;
    };

    let mut tier0_file_to_unit: BTreeMap<String, String> = BTreeMap::new();
    let mut tier0_imports: Vec<(usize, String, Vec<String>)> = Vec::new();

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

        let Some(language) = spec
            .language
            .as_deref()
            .and_then(Language::parse)
            .or_else(|| infer_language_from_path(root, &unit_dir, &spec.files))
        else {
            continue;
        };
        let role = spec.role.as_deref().and_then(Role::parse);

        let mut facts = Vec::new();
        let mut src_test_files = Vec::new();
        let mut has_no_std = None;
        let mut has_extern_std = false;
        let unit_idx = units.len();
        let unit_is_test = role.is_some_and(Role::is_testing);

        if is_tier0_file_unit {
            for rel_file in &spec.files {
                let full = unit_dir.join(rel_file);
                let mut target_files = Vec::new();
                if full.is_dir() {
                    collect_files(
                        &full,
                        &|p| matches_lang_extension(language, p),
                        &mut target_files,
                    );
                } else if full.is_file() {
                    target_files.push(full);
                }
                for f in target_files {
                    let rel = rel_posix(root, &f);
                    scanned_unit_files.insert(rel.clone());
                    tier0_file_to_unit.insert(rel.clone(), spec.name.clone());
                    let Ok(src) = fs::read_to_string(&f) else {
                        continue;
                    };
                    let analysis: FileAnalysis =
                        extract::analyze_source(language, &rel, &src, unit_is_test);
                    if !analysis.local_imports.is_empty() {
                        tier0_imports.push((unit_idx, rel.clone(), analysis.local_imports));
                    }
                    facts.extend(analysis.facts);
                }
            }
        } else {
            let src_dir = unit_dir.join("src");
            let mut src_files = Vec::new();
            collect_files(
                &src_dir,
                &|p| matches_lang_extension(language, p),
                &mut src_files,
            );
            for f in src_files {
                let rel = rel_posix(root, &f);
                scanned_unit_files.insert(rel.clone());
                if let Some(fname) = f.file_name().and_then(|n| n.to_str())
                    && (fname.ends_with("_test.rs") || is_ts_test_file(&f))
                {
                    src_test_files.push(rel.clone());
                }
                let Ok(src) = fs::read_to_string(&f) else {
                    continue;
                };
                let analysis = extract::analyze_source(language, &rel, &src, unit_is_test);
                if language == Language::Rust && f == src_dir.join("lib.rs") {
                    has_no_std = Some(analysis.has_no_std);
                    has_extern_std = analysis.has_extern_std;
                }
                facts.extend(analysis.facts);
            }
        }

        units.push(Unit {
            name: spec.name,
            manifest_path: String::from("foundations/arch.toml"),
            language,
            role,
            context: spec.context,
            ffi_adr: spec.ffi_adr,
            prod_deps: spec.prod_deps,
            is_tier0_file_unit,
            has_workspace_lints: true,
            has_tsconfig: true,
            require_no_std: true,
            has_no_std,
            has_extern_std,
            lib_path: None,
            src_test_files,
            facts,
        });
    }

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

fn is_test_source_path(rel: &str) -> bool {
    if rel
        .split('/')
        .any(|seg| seg == "fixtures" || seg == "resources")
    {
        return false;
    }
    let path = Path::new(rel);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let is_known_lang = matches!(
        ext,
        "rs" | "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs"
    );
    if !is_known_lang {
        return false;
    }
    let in_test_dir = rel.starts_with("tests/")
        || rel.starts_with("test/")
        || rel.contains("/tests/")
        || rel.contains("/test/");
    if in_test_dir {
        return true;
    }
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    fname.contains(".test.")
        || fname.contains(".spec.")
        || fname.ends_with("_test.rs")
        || fname.ends_with("_tests.rs")
}

fn language_for_file(path: &Path) -> Option<Language> {
    let ext = path.extension().and_then(|e| e.to_str())?;
    match ext {
        "rs" => Some(Language::Rust),
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Language::TypeScript),
        _ => None,
    }
}

fn scan_test_files(
    root: &Path,
    scanned_unit_files: &BTreeSet<String>,
    facts_out: &mut Vec<SourceFact>,
) {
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
        let rel = rel_posix(root, &path);
        if scanned_unit_files.contains(&rel) {
            continue;
        }
        let Some(language) = language_for_file(&path) else {
            continue;
        };
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let analysis = extract::analyze_source(language, &rel, &content, true);
        for fact in analysis.facts {
            if matches!(
                fact.kind,
                FactKind::UnscopedTestIo | FactKind::TestSpawnsProcess
            ) {
                facts_out.push(fact);
            }
        }
    }
}
