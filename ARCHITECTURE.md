# Architecture — `arch-check`

Polyglot Clippy-style architectural lint checker operating exclusively on source code and manifests across Rust, TypeScript, Blood, and Tier-0 repos.

## Shape

1. **`crates/core` (`domain`, `#![no_std]`):** Normalized source/manifest IR, Clippy-style lint engine (named lints, groups, `deny`/`warn`/`allow` levels, explanations), and Rust ambient-authority `clippy.toml` renderer.
2. **`crates/tree-sitter-blood` (`adapter-driven`, `ffi_adr = "D2"`):** Isolated C ABI adapter for the official Anomaly Blood Tree-sitter grammar.
3. **`crates/cli` (`entry`):** Manifest scanners, Tree-sitter / external-plugin fact extractors, `[lints]` config loader, and CLI subcommands (`check`, `list`, `explain`, `ambient`, `fixtures`).

## ADRs

- [D1: Polyglot Three-Layer Fitness Engine](docs/adr/D1-polyglot-three-layer-engine.md)
- [D2: Vendored Official Anomaly Blood Tree-sitter FFI Adapter](docs/adr/D2-vendored-blood-tree-sitter-ffi.md)
