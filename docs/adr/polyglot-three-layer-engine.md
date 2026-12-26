# Polyglot Manifest Graph + Native Static Analysis

- **Status:** Proposed
- **Date:** 2026-12-26
- **Context:** Reimplementing source-level static analysis with custom AST walkers duplicates mature, type-aware Rust and TypeScript tooling while drifting from language semantics.

## Decision

Split architectural enforcement cleanly between a minimal polyglot graph checker and native language static analysis tools:

1. **Universal Graph Core (`crates/core`):** Evaluates workspace structure and role-matrix dependency lints (`structure`, `dependencies`) once over a normalized manifest IR with Clippy-style `deny`/`warn`/`allow` levels.
2. **Manifest & Structure Scanners (`crates/cli`):** Parse `Cargo.toml`, `package.json`, `foundations/arch.toml`, and `foundations/domain-deps.txt` with real parsers (`toml`, `serde_json`) — zero custom source-code AST scraping.
3. **Native Static Analysis Contract:** Source-level invariants (purity, safety, suppressions, disallowed APIs/subprocesses/test I/O, module cycles) are enforced directly by native tools (`rustc`, `clippy` + `clippy.toml`, `cargo-deny` for Rust; `tsc`, `biome`, `dependency-cruiser` for TypeScript).

## Revisit When

- A cross-language architectural invariant cannot be expressed in either workspace manifests or native Rust/TypeScript static analysis tools.

## Trade-offs

| Dimension | Manifest Graph + Native Tools (Chosen) | Custom Tree-sitter Extractors | Per-Language Ad-hoc Scripts |
| :--- | :--- | :--- | :--- |
| Type & macro accuracy | Full compiler/linter fidelity | Syntactic approximations only | Fragile |
| Maintenance surface | Minimal pure-Rust manifest scanner | Thousands of lines of AST rules | Chronic drift across repos |
| Cross-language role graph | Single pure `#![no_std]` engine | Single engine | Duplicated per language |
