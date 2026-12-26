use std::path::PathBuf;
const SPEC: &str = include_str!("../spec/README.md");
fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }
fn fixtures_root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures") }
#[test]
fn violates_test_io_boundary() {
    let _ = SPEC;
    let _ = std::fs::read_to_string(root().join("src/lib.rs"));
    let _ = std::fs::write("out.txt", "x");
    let fixtures_dir = fixtures_root();
    let _ = std::fs::write(fixtures_dir.join("sample.txt"), "x");
    let tmp = std::env::temp_dir();
    let _ = std::fs::write(tmp.join("crates/demo/Cargo.toml"), "[package]");
    let gen_rs = tmp.join("src/lib.rs");
    let _ = std::fs::write(&gen_rs, "pub fn f() {}");
}
