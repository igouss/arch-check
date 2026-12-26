use std::process::Command;

#[test]
fn spawns_cli() {
    let _ = Command::new("demo").output();
}
