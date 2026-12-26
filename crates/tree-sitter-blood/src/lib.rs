use tree_sitter_language::LanguageFn;

#[expect(unsafe_code, reason = "D2: Tree-sitter C ABI parser entry point")]
unsafe extern "C" {
    fn tree_sitter_blood() -> *const ();
}

#[expect(unsafe_code, reason = "D2: Wrap standard Tree-sitter C ABI entry point")]
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_blood) };
