use std::path::{Path, PathBuf};

const FIX: &str = include_str!("../fixtures/sample.txt");
const RES: &str = include_str!("../resources/sample.json");

#[test]
fn reads_fixtures_resources_and_writes_scratch_data() {
    let _ = (FIX, RES);
    let _ = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.txt"));
    let _ = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/sample.json"));
    let dir = std::env::temp_dir();
    let _ = std::fs::write(dir.join("out.json"), "{}");
    let _ = std::fs::read_to_string(dir.join("out.json"));
    let scratch = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/scratch");
    let _ = std::fs::write(scratch.join("state.txt"), "ok");
}
