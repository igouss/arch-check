#[test]
fn generates_source_in_temp_dir() {
    let tmp = std::env::temp_dir();
    let gen_rs = tmp.join("src/lib.rs");
    let _ = std::fs::write(&gen_rs, "pub fn f() {}");
}
