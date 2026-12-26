# Vendored Official Anomaly Blood Tree-sitter FFI Adapter

- **Status:** Proposed
- **Date:** 2026-12-26
- **Context:** Blood's official Tree-sitter grammar is distributed as generated C sources rather than a crates.io package, requiring a minimal `unsafe extern "C"` FFI boundary.

## Decision

Confine the Blood Tree-sitter C ABI binding inside a dedicated driven adapter crate (`crates/tree-sitter-blood`, `ffi_adr = "vendored-blood-tree-sitter-ffi"`) while keeping `unsafe_code` forbidden in `crates/core` and denied workspace-wide.

## Revisit When

- Anomaly publishes an official `tree-sitter-blood` crate on crates.io — delete `crates/tree-sitter-blood` and depend on it directly.

## Trade-offs

| Dimension | Isolated FFI Adapter (Chosen) | Hand-Rolled Rust Lexer | Spawning Blood LSP |
| :--- | :--- | :--- | :--- |
| Grammar fidelity | Exact upstream CST | Drifts on syntax changes | Full grammar, heavy process overhead |
| Safety boundary | Confined to one ADR-exempt adapter | Zero `unsafe` | Zero `unsafe` in-process |
| Build setup | Reuses `cc` build dep | No C compilation | Requires external LSP binary |
