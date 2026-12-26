# D2: Vendored Official Anomaly Blood Tree-sitter FFI Adapter

- **Status:** Proposed
- **Date:** 2026-12-26
- **Context:** Blood (`v0.0.23`) publishes an official Tree-sitter grammar (`anomalyco/blood/editors/tree-sitter`), pre-generated to C11 (`parser.c` + `scanner.c`, ABI 15) in `LegacyCodeHQ/vscode-blood`. Calling a C Tree-sitter grammar from Rust requires a 5-line `unsafe extern "C"` FFI boundary, identical to `tree-sitter-rust` and `tree-sitter-typescript`.

## Decision

Isolate the Tree-sitter Blood C ABI binding inside a dedicated driven adapter crate (`crates/tree-sitter-blood`) declaring `ffi_adr = "D2"` under `[package.metadata.arch]`, and keep `unsafe_code` denied workspace-wide (and `#![forbid(unsafe_code)]` in `crates/core`).

## Revisit When

- Anomaly publishes an official `tree-sitter-blood` crate on crates.io — delete `crates/tree-sitter-blood` and depend on the published crate directly.

## Trade-offs

| Dimension | Isolated `crates/tree-sitter-blood` FFI Adapter (Chosen) | Hand-Rolled Pure-Rust Blood Lexer | Spawning `blood-language-server` LSP |
| :--- | :--- | :--- | :--- |
| Grammar fidelity | Exact Blood `v0.0.23` CST (including manifests, `needs`, `scope`/`fork`, `test`/`prop`, raw strings) | Drifts on new Blood syntax and lacks full CST | Full grammar, but heavy stateful LSP process overhead |
| Safety boundary | Confined to 5 lines in one ADR-exempt adapter crate | Zero `unsafe` | Zero `unsafe` in-process |
| Build dependencies | Only `cc` (already required by `tree-sitter-rust`/`typescript`) | Zero C compilation | Requires installing external `blood-language-server` binary |
