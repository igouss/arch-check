use std::path::PathBuf;

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

#[test]
fn mutates_fixture() {
    let fixtures_dir = fixtures_root();
    let _ = std::fs::write(fixtures_dir.join("sample.txt"), "x");
}
