use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_arch-check"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repo root")
}

/// covers: F7.4
#[test]
fn all_cross_language_negative_fixtures_fail_with_expected_rule_ids() {
    let fixtures_dir = repo_root().join("tests/fixtures");
    let output = Command::new(bin())
        .arg("fixtures")
        .arg(&fixtures_dir)
        .output()
        .expect("run fixtures");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "fixture parity suite failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("56 negative fixtures verified"),
        "expected 56 fixtures verified, got: {stdout}"
    );
}

/// covers: F1.1, F1.2, F3.3, F5.3
#[test]
fn ast_extractors_avoid_false_positives_on_strings_comments_and_private_items() {
    let tmp = std::env::temp_dir().join("arch-check-fp-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("packages/clean/src")).unwrap();
    fs::create_dir_all(tmp.join("crates/clean/src")).unwrap();
    fs::create_dir_all(tmp.join("foundations")).unwrap();

    fs::write(
        tmp.join("foundations/ambient.toml"),
        "[[authority]]\nname = \"wall-clock\"\nglobals = [\"Date.now\"]\npaths = [\"std::time::SystemTime::now\"]\ntypes = []\nimports = []\ngranted = []\n",
    )
    .unwrap();

    // TypeScript clean package with strings/comments/member-access that would trip naive regexes
    fs::write(
        tmp.join("packages/clean/package.json"),
        r#"{"name":"clean-ts","arch":{"role":"domain","maxExports":2}}"#,
    )
    .unwrap();
    fs::write(tmp.join("packages/clean/tsconfig.json"), "{}").unwrap();
    fs::write(
        tmp.join("packages/clean/src/index.ts"),
        r#"
// mentions fetch(), Date.now(), process.env, console.log, async, any in normal prose
const msg = "import fs from 'node:fs'; fetch(); window.location; Date.now(); console.log()"
export function check(obj: { window: string; fetch: () => string }): string {
  return obj.window + obj.fetch() + msg
}
export type MenuList = Array<string>
"#,
    )
    .unwrap();

    // Rust clean crate with pub(crate) items, strings mentioning unsafe/println!, and synced clippy.toml
    fs::write(
        tmp.join("crates/clean/Cargo.toml"),
        "[package]\nname = \"clean-rs\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lints]\nworkspace = true\n[package.metadata.arch]\nrole = \"domain\"\nmax_pub_items = 2\n",
    )
    .unwrap();
    fs::write(
        tmp.join("crates/clean/src/lib.rs"),
        r#"#![no_std]
pub(crate) fn internal_a() -> &'static str { "unsafe { println!(\"hi\"); std::fs::read }" }
pub(crate) fn internal_b() {}
pub(crate) fn internal_c() {}
pub fn alpha() {}
pub fn beta() {}
"#,
    )
    .unwrap();

    // Sync ambient clippy.toml first, then check
    let sync = Command::new(bin())
        .arg("ambient")
        .arg(&tmp)
        .output()
        .expect("run ambient");
    assert!(sync.status.success());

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

/// covers: F1.1
#[test]
fn external_extractor_plugin_enforces_rules_for_arbitrary_language() {
    let tmp = std::env::temp_dir().join("arch-check-plugin-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("foundations")).unwrap();
    fs::create_dir_all(tmp.join("svc/src")).unwrap();

    fs::write(
        tmp.join("foundations/extractors.toml"),
        r#"
[[extractor]]
language = "python"
extensions = ["py"]
command = ["python3", "-c", "import json,sys; d=json.load(sys.stdin); facts=[{'kind':'host_import','path':d['path'],'line':1,'detail':'os'}] if 'import os' in d['content'] else []; print(json.dumps({'facts':facts,'export_count':1}))"]
"#,
    )
    .unwrap();
    fs::write(
        tmp.join("foundations/arch.toml"),
        "[[unit]]\nname = \"py-core\"\npath = \"svc\"\nlanguage = \"python\"\nrole = \"domain\"\n",
    )
    .unwrap();
    fs::write(tmp.join("svc/src/model.py"), "import os\n").unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .output()
        .expect("run check with plugin");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = fs::remove_dir_all(&tmp);
    assert!(!output.status.success(), "plugin should have flagged F1.1");
    assert!(
        stderr.contains("F1.1 svc/src/model.py:1"),
        "expected F1.1 finding from external extractor, got: {stderr}"
    );
}

/// covers: F1.1, F2.12, F1.2
#[test]
fn blood_tree_sitter_catches_needs_and_inline_tests_without_string_false_positives() {
    let tmp = std::env::temp_dir().join("arch-check-blood-cst-test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("foundations")).unwrap();
    fs::create_dir_all(tmp.join("packages/clean/src")).unwrap();
    fs::create_dir_all(tmp.join("packages/bad/src")).unwrap();

    fs::write(
        tmp.join("workspace.blood"),
        "Workspace {\n  toolchain: \"0.0.23\"\n  members: [\"packages/clean\", \"packages/bad\"]\n  grants: []\n}\n",
    )
    .unwrap();
    fs::write(tmp.join("blood-lint.json"), "{\"lexicon\": true}\n").unwrap();
    fs::write(
        tmp.join("foundations/arch.toml"),
        "[[unit]]\nname = \"clean\"\npath = \"packages/clean\"\nrole = \"domain\"\nmax_pub_items = 2\n\n[[unit]]\nname = \"bad\"\npath = \"packages/bad\"\nrole = \"domain\"\nffi_adr = \"D99\"\n",
    )
    .unwrap();

    fs::write(
        tmp.join("packages/clean/package.blood"),
        "Package {\n  name: \"clean\"\n  caps: []\n}\n",
    )
    .unwrap();
    fs::write(
        tmp.join("packages/clean/src/lib.blood"),
        "// mentions extern, scope, fork, needs, std.sys.Fs in comment\npub fn label() -> str {\n    \"extern service X; scope { fork {} }; std.sys.Fs.read_text\"\n}\n",
    )
    .unwrap();

    fs::write(
        tmp.join("packages/bad/package.blood"),
        "Package {\n  name: \"bad\"\n  caps: []\n}\n",
    )
    .unwrap();
    fs::write(
        tmp.join("packages/bad/src/lib.blood"),
        "pub fn impure() needs { Clock } { () }\ntest \"inline\" { () }\nextern service C { fn f() }\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .arg("check")
        .arg(&tmp)
        .output()
        .expect("run blood check");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = fs::remove_dir_all(&tmp);

    assert!(!output.status.success());
    assert!(
        !stderr.contains("packages/clean"),
        "false positive on clean Blood file: {stderr}"
    );
    assert!(stderr.contains("F1.1 packages/bad/src/lib.blood:1"), "missing F1.1: {stderr}");
    assert!(stderr.contains("F2.12 packages/bad/src/lib.blood:2"), "missing F2.12: {stderr}");
    assert!(stderr.contains("F1.2 packages/bad/src/lib.blood:3"), "missing F1.2 on dangling ffi_adr: {stderr}");
}

/// covers: F4.2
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
        stderr.contains("F4.2 core-pkg/Cargo.toml") && stderr.contains("reqwest"),
        "expected F4.2 naming unwrapped package reqwest, got: {stderr}"
    );
}

/// covers: F1.1, F1.5, F2.12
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
