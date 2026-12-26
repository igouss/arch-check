use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use arch_check_core::{Lint, lint_catalog};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_arch-check"))
}

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .canonicalize()
        .expect("canonical fixtures root")
}

fn collect_fixture_dirs(dir: &Path, out: &mut Vec<(Lint, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(lint) = Lint::parse(name) {
            out.push((lint, path));
        } else {
            collect_fixture_dirs(&path, out);
        }
    }
}

#[test]
fn all_cross_language_negative_fixtures_fail_with_expected_lints() {
    let fixtures_dir = fixtures_root();
    let mut fixtures = Vec::new();
    collect_fixture_dirs(&fixtures_dir, &mut fixtures);
    assert_eq!(
        fixtures.len(),
        29,
        "expected 29 negative fixtures (13 rust + 13 typescript + 3 tier0), got {}",
        fixtures.len()
    );

    for (expected_lint, fixture_path) in &fixtures {
        let output = Command::new(bin())
            .arg("check")
            .arg(fixture_path)
            .output()
            .expect("run check on fixture");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "expected fixture {} to fail with arch::{expected_lint}",
            fixture_path.display()
        );
        let needle = format!("error[arch::{expected_lint}]");
        assert!(
            stderr.contains(&needle),
            "expected fixture {} to report {needle}, got:\n{stderr}",
            fixture_path.display()
        );
    }

    for info in lint_catalog() {
        for suite in ["rust", "typescript"] {
            assert!(
                fixtures_dir.join(suite).join(info.lint.as_str()).is_dir(),
                "missing {suite} negative fixture for arch::{}",
                info.lint
            );
        }
    }
}

#[test]
fn ast_extractors_avoid_false_positives_on_strings_comments_and_private_items() {
    let tmp = std::env::temp_dir().join("arch-check-fp-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("packages/clean/src")).unwrap();
    fs::create_dir_all(tmp.join("crates/clean/src")).unwrap();

    fs::write(
        tmp.join("packages/clean/package.json"),
        r#"{"name":"clean-ts","arch":{"role":"domain"}}"#,
    )
    .unwrap();
    fs::write(tmp.join("packages/clean/tsconfig.json"), "{}").unwrap();
    fs::write(
        tmp.join("packages/clean/src/index.ts"),
        r#"
// mentions fetch(), Date.now(), process.env, console.log, async, any in comment
const msg = "import fs from 'node:fs'; fetch(); window.location; Date.now(); console.log()"
export function check(obj: { window: string; fetch: () => string }): string {
  return obj.window + obj.fetch() + msg
}
export type MenuList = Array<string>
"#,
    )
    .unwrap();

    fs::write(
        tmp.join("crates/clean/Cargo.toml"),
        "[package]\nname = \"clean-rs\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lints]\nworkspace = true\n[package.metadata.arch]\nrole = \"domain\"\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/clean/src/lib.rs"),
        r#"#![no_std]
// implementation comments are permitted
pub(crate) fn internal_a() -> &'static str { "unsafe { println!(\"hi\"); std::fs::read }" }
pub(crate) fn internal_b() {}
pub(crate) fn internal_c() {}
pub fn alpha() {}
pub fn beta() {}
"#,
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .arg("--format")
        .arg("json")
        .output()
        .expect("run check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = fs::remove_dir_all(&tmp);
    assert!(
        output.status.success(),
        "false positives found:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(stdout.contains("\"ok\": true"));
}

#[test]
fn rust_workspace_outside_crates_and_renamed_deps_are_checked() {
    let tmp = std::env::temp_dir().join("arch-check-root-ws-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("core-pkg/src")).unwrap();
    fs::create_dir_all(tmp.join("foundations")).unwrap();

    fs::write(tmp.join("foundations/domain-deps.txt"), "serde\n").unwrap();
    fs::write(
        tmp.join("Cargo.toml"),
        "[workspace]\nmembers = [\"core-pkg\"]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("core-pkg/Cargo.toml"),
        "[package]\nname = \"core-pkg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lints]\nworkspace = true\n[package.metadata.arch]\nrole = \"domain\"\n[dependencies]\nhttp_alias = { package = \"reqwest\", version = \"0.12\" }\n",
    )
    .unwrap();
    fs::write(tmp.join("core-pkg/src/lib.rs"), "#![no_std]\n").unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .output()
        .expect("run root ws check");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = fs::remove_dir_all(&tmp);

    assert!(!output.status.success());
    assert!(
        stderr.contains("error[arch::unlisted_domain_dep] core-pkg/Cargo.toml")
            && stderr.contains("reqwest"),
        "expected unlisted_domain_dep naming reqwest, got: {stderr}"
    );
}

#[test]
fn rust_std_pure_opt_in_and_cfg_doctest_pass_without_false_positives() {
    let tmp = std::env::temp_dir().join("arch-check-doctest-nostd-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/pure/src")).unwrap();

    fs::write(
        tmp.join("crates/pure/Cargo.toml"),
        "[package]\nname = \"pure\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lints.rust]\nunsafe_code = \"forbid\"\n[package.metadata.arch]\nrole = \"domain\"\nno_std = false\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/pure/src/lib.rs"),
        "#[cfg(doctest)]\nstruct Readme;\npub fn answer() -> u32 { 42 }\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .output()
        .expect("run doctest check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = fs::remove_dir_all(&tmp);

    assert!(
        output.status.success(),
        "unexpected failure on std-pure + #[cfg(doctest)]:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn clippy_style_cli_flags_toml_config_and_explain_work_end_to_end() {
    let tmp = std::env::temp_dir().join("arch-check-clippy-flags-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("foundations")).unwrap();
    fs::create_dir_all(tmp.join("src")).unwrap();

    fs::write(
        tmp.join("foundations/arch.toml"),
        "[lints]\nasync_in_domain = \"warn\"\n\n[[unit]]\nname = \"core\"\npath = \".\"\nlanguage = \"typescript\"\nrole = \"domain\"\nfiles = [\"src/core.ts\"]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("src/core.ts"),
        "export async function run(): Promise<number> { return 1 }\n",
    )
    .unwrap();

    let warn_run = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .output()
        .expect("run warn check");
    let warn_stderr = String::from_utf8_lossy(&warn_run.stderr);
    assert!(warn_run.status.success(), "warn should pass: {warn_stderr}");
    assert!(
        warn_stderr.contains("warning[arch::async_in_domain]"),
        "expected warning diagnostic: {warn_stderr}"
    );

    let deny_warn = Command::new(bin())
        .args(["check", tmp.to_str().unwrap(), "-D", "warnings"])
        .output()
        .expect("run -D warnings");
    assert!(
        !deny_warn.status.success(),
        "-D warnings must fail on warnings"
    );
    assert!(
        String::from_utf8_lossy(&deny_warn.stderr).contains("error[arch::async_in_domain]")
    );

    let allow_run = Command::new(bin())
        .args(["check", tmp.to_str().unwrap(), "-A", "arch::purity"])
        .output()
        .expect("run -A purity");
    assert!(allow_run.status.success());
    assert!(String::from_utf8_lossy(&allow_run.stderr).trim().is_empty());

    let explain = Command::new(bin())
        .args(["explain", "impure_core"])
        .output()
        .expect("run explain");
    let explain_out = String::from_utf8_lossy(&explain.stdout);
    let _ = fs::remove_dir_all(&tmp);
    assert!(explain.status.success());
    assert!(explain_out.contains("Lint:        arch::impure_core"));
    assert!(explain_out.contains("Group:       arch::purity"));
}

#[test]
fn test_reads_repo_files_is_blocked_while_fixtures_and_temp_dirs_pass() {
    let tmp = std::env::temp_dir().join("arch-check-test-reads-repo-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("crates/clean/src")).unwrap();
    fs::create_dir_all(tmp.join("crates/clean/tests")).unwrap();
    fs::create_dir_all(tmp.join("packages/clean-ts/src")).unwrap();
    fs::create_dir_all(tmp.join("packages/clean-ts/tests")).unwrap();
    fs::create_dir_all(tmp.join("crates/bad/src")).unwrap();
    fs::create_dir_all(tmp.join("crates/bad/tests")).unwrap();

    fs::write(
        tmp.join("crates/clean/Cargo.toml"),
        "[package]\nname = \"clean\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lints]\nworkspace = true\n[package.metadata.arch]\nrole = \"domain\"\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/clean/src/lib.rs"),
        "#![no_std]\n//! Module docs.\n/// Public function docs.\npub fn ok() -> u32 { 1 }\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/clean/tests/ok.rs"),
        "const FIX: &str = include_str!(\"../fixtures/sample.txt\");\n#[test]\nfn reads_fixture_and_temp() {\n    let _ = FIX;\n    let _ = std::fs::read_to_string(std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"fixtures/sample.txt\"));\n    let dir = std::env::temp_dir();\n    let _ = std::fs::read_to_string(dir.join(\"out.json\"));\n}\n",
    )
    .unwrap();

    fs::write(
        tmp.join("packages/clean-ts/package.json"),
        r#"{"name":"clean-ts","arch":{"role":"domain"}}"#,
    )
    .unwrap();
    fs::write(tmp.join("packages/clean-ts/tsconfig.json"), "{}").unwrap();
    fs::write(
        tmp.join("packages/clean-ts/src/index.ts"),
        "#!/usr/bin/env node\n/** Public JSDoc. */\nexport const ok = 1;\n",
    )
    .unwrap();
    fs::write(
        tmp.join("packages/clean-ts/tests/ok.test.ts"),
        "import { readFileSync } from \"node:fs\";\nimport { readdir } from \"node:fs/promises\";\nimport { join } from \"node:path\";\nexport async function run(stateDir: string) {\n  await readdir(join(stateDir, \"test\"));\n  return readFileSync(join(stateDir, \"state.json\"), \"utf8\");\n}\n",
    )
    .unwrap();

    fs::write(
        tmp.join("crates/bad/Cargo.toml"),
        "[package]\nname = \"bad\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lints]\nworkspace = true\n[package.metadata.arch]\nrole = \"domain\"\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/bad/src/lib.rs"),
        "#![no_std]\npub fn x() -> u32 { 1 }\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/bad/tests/bad.rs"),
        "use std::path::PathBuf;\nconst SPEC: &str = include_str!(\"../spec/README.md\");\nfn root() -> PathBuf { PathBuf::from(env!(\"CARGO_MANIFEST_DIR\")) }\n#[test]\nfn reads_repo() {\n    let _ = SPEC;\n    let _ = std::fs::read_to_string(root().join(\"src/lib.rs\"));\n}\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .output()
        .expect("run test_reads_repo_files check");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = fs::remove_dir_all(&tmp);

    assert!(!output.status.success());
    assert!(
        !stderr.contains("crates/clean") && !stderr.contains("packages/clean-ts"),
        "false positive on clean units/tests: {stderr}"
    );
    assert!(
        stderr.contains("error[arch::test_reads_repo_files] crates/bad/tests/bad.rs:2"),
        "missing include_str test_reads_repo_files: {stderr}"
    );
    assert!(
        stderr.contains("error[arch::test_reads_repo_files] crates/bad/tests/bad.rs:7"),
        "missing anchored read test_reads_repo_files: {stderr}"
    );
}
