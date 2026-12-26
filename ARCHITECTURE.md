# Architecture — `arch-check`

Polyglot architectural fitness checker operating exclusively on source code and manifests across Rust, TypeScript, Blood, and Tier-0 repos.

## Shape

1. **`crates/core` (`domain`, `#![no_std]`):** Normalized repo IR, pure source & dependency-graph rule engine (`F1.1`–`F5.3`, `F7.4`), and ambient-authority config renderer (`F5.3`).
2. **`crates/tree-sitter-blood` (`adapter-driven`, `ffi_adr = "D2"`):** Isolated C ABI adapter for the official Anomaly Blood Tree-sitter grammar.
3. **`crates/cli` (`entry`):** Manifest scanners, Tree-sitter / external-plugin fact extractors, and CLI subcommands (`check`, `list`, `ambient`, `fixtures`).

## ADRs

- [D1: Polyglot Three-Layer Fitness Engine](docs/adr/D1-polyglot-three-layer-engine.md)
- [D2: Vendored Official Anomaly Blood Tree-sitter FFI Adapter](docs/adr/D2-vendored-blood-tree-sitter-ffi.md)
