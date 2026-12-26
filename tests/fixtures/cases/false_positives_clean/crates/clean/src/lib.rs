#![no_std]
// implementation comments are permitted
pub(crate) fn internal_a() -> &'static str { "unsafe { println!(\"hi\"); std::fs::read }" }
pub(crate) fn internal_b() {}
pub(crate) fn internal_c() {}
pub fn alpha() {}
pub fn beta() {}
