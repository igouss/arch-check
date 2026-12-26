# D1: Polyglot Three-Layer Fitness Engine

- **Status:** Proposed
- **Date:** 2026-12-26
- **Context:** Per-language template checkers (`crates/checks`, `packages/checks`, `main.blood`, `scripts/check-docs.mjs`) drift rapidly across languages and cannot enforce rules on Tier-0 flat repos or polyglot workspaces without copy-paste duplication.

## Decision

Implement one standalone Rust CLI (`arch-check`) split into three layers:

1. **Universal Core (`crates/core`, `#![no_std]`):** Enforces all docs/ADR/spec rules (`F7.6`–`F7.8`), dependency/role/quantum graph laws (`F1.5`, `F4.1`–`F4.7`), and source-fact laws (`F1.1`, `F1.2`, `F2.3`, `F2.9`, `F2.12`, `F3.1`–`F3.3`, `F5.3`) once over a normalized IR.
2. **Language Fact Extractors (`crates/cli`):** Extract manifest metadata and AST/CST source facts using real Tree-sitter parsers (`tree-sitter-rust`, `tree-sitter-typescript`, `tree-sitter-blood` pinned to Blood `v0.0.23`, plus an external JSON extractor protocol for any future language).
3. **Native Toolchain Contract:** Compiler-only invariants (`F1.3` zero warnings, `F2.1` exhaustive matches, `wasm32v1-none` `#![no_std]`, `tsc --noEmit`, Blood `caps: []`) remain enforced by each language's native compiler; `arch-check` verifies the toolchain config and reports honest enforcement layers via `arch-check list`.

## Revisit When

- A supported language requires full type-resolution across files for a fitness rule that neither Tree-sitter nor its native linter/compiler can enforce.
- Anomaly publishes an official `tree-sitter-blood` crate on crates.io — replace `crates/tree-sitter-blood` per [D2](D2-vendored-blood-tree-sitter-ffi.md).

## Trade-offs

| Dimension | Single Polyglot Rust CLI + Extractors (Chosen) | Per-Language Native Checkers | Glue of Separate Off-the-Shelf Linters |
| :--- | :--- | :--- | :--- |
| Cross-language parity | Full parity from one pure rule engine | Chronic $O(N \times R)$ drift | Fragmented rules; no shared role/quantum IR |
| Adding a new language | Add manifest extractor + AST fact extractor | Rewrite every rule from scratch | Multi-tool config glue per repo |
| Tier-0 & polyglot repos | First-class via `foundations/arch.toml` | Unsupported without custom scripts | Awkward per-language wrappers |
| Type-level semantic proofs | Delegated to Layer 3 native compilers | Can call compiler APIs directly | Delegated to native compilers |
