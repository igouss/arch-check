#[test]
fn writes_cwd() {
    let _ = std::fs::write("out.txt", "x");
}
