const FIX: &str = include_str!("../fixtures/sample.txt");
#[test]
fn reads_fixture_and_temp() {
    let _ = FIX;
    let _ = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample.txt"));
    let dir = std::env::temp_dir();
    let _ = std::fs::read_to_string(dir.join("out.json"));
}
