# Architecture — `arch-check`

`arch-check` enforces architectural fitness functions uniformly across **Rust**, **TypeScript**, **Blood**, **Tier-0 flat repos**, **polyglot workspaces**, and **Markdown doc/spec hubs**, and is extensible to any language.

## Shape

1. **`crates/core` (`role = "domain"`, `#![no_std]` + `alloc`):**
   - Normalized intermediate representation (`RepoSnapshot`, `Unit`, `SourceFacts`, `DocFile`, `AdrFile`).
   - All universal, graph, source, and documentation rules (`F1.1`–`F7.8`) implemented **once** as pure functions returning deterministic findings.
   - Pure Rust `clippy.toml` ambient-authority section renderer (`F5.3`).
2. **`crates/tree-sitter-blood` (`role = "adapter-driven"`, `ffi_adr = "D2"`):**
   - Isolated 5-line C ABI binding to the official Anomaly Blood Tree-sitter grammar (`v0.0.23`, ABI 15).
3. **`crates/cli` (`role = "entry"`):**
   - Manifest & repo scanner (`Cargo.toml`, `package.json`, `workspace.blood`/`package.blood`, universal/Tier-0 `foundations/arch.toml`).
   - Source fact extractors:
     - Rust (`tree-sitter-rust`)
     - TypeScript / TSX / JS (`tree-sitter-typescript`)
     - Blood (`tree-sitter-blood` — official Anomaly Blood v0.0.23 CST)
     - External plugin hook (`foundations/extractors.toml`) for any additional language.
   - Subcommands: `check`, `list`, `ambient`, `fixtures`.

## ADRs

- [D1: Polyglot Three-Layer Fitness Engine](docs/adr/D1-polyglot-three-layer-engine.md)
- [D2: Vendored Official Anomaly Blood Tree-sitter FFI Adapter](docs/adr/D2-vendored-blood-tree-sitter-ffi.md)
