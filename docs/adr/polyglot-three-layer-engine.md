# Polyglot Manifest Graph + Native Static Analysis

- **Status:** Proposed
- **Date:** 2026-12-26
- **Context:** Reimplementing source-level static analysis with custom AST walkers duplicates mature, type-aware language tooling while drifting from bleeding-edge language semantics. Both source-level analysis and architectural enforcement are continuous WIP in this greenfield stack.

## Decision

Split architectural enforcement cleanly between a minimal polyglot graph checker and native language static analysis tools:

1. **Universal Graph Core (`crates/core`):** Evaluates workspace structure and role-matrix dependency lints once over a normalized manifest IR with Clippy-style `deny`/`warn`/`allow` levels.
2. **Manifest & Structure Scanners (`crates/cli`):** Parse workspace manifests and architecture metadata with real parsers—zero custom source-code AST scraping.
3. **Native Static Analysis Contract (Continuous WIP):** Source-level invariants (purity, safety, suppressions, disallowed APIs, module boundaries, state-machine hygiene) are enforced directly by native compilers and linters, discovered from each repository's active configs rather than duplicated in prose.

## Revisit When

- A cross-language architectural invariant cannot be expressed in either workspace manifests or native static analysis tools.

## Trade-offs

| Dimension | Manifest Graph + Native Tools (Proposed) | Custom Tree-sitter Extractors | Per-Language Ad-hoc Scripts |
| :--- | :--- | :--- | :--- |
| Type & macro accuracy | Full compiler/linter fidelity | Syntactic approximations only | Fragile |
| Maintenance surface | Minimal pure-Rust manifest scanner | Thousands of lines of AST rules | Chronic drift across repos |
| Cross-language role graph | Single pure `#![no_std]` engine | Single engine | Duplicated per language |
