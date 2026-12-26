use std::path::PathBuf;
const SPEC: &str = include_str!("../spec/README.md");
fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }
#[test]
fn reads_repo() {
    let _ = SPEC;
    let _ = std::fs::read_to_string(root().join("src/lib.rs"));
}
