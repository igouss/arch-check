# Polyglot Three-Layer Fitness Engine

- **Status:** Proposed
- **Date:** 2026-12-26
- **Context:** Per-language template checkers drift across languages and cannot enforce rules uniformly on Tier-0 flat repos or polyglot workspaces.

## Decision

Split `arch-check` into three layers with project-agnostic, Clippy-style lint names (`arch::<lint>`), lint groups, and `deny`/`warn`/`allow` levels:

1. **Universal Core (`crates/core`):** Evaluates dependency-graph, boundary, structure, purity, safety, hygiene, and ambient-authority lints once over a normalized source/manifest IR (operating strictly on code, never documentation).
2. **Language Fact Extractors (`crates/cli`):** Extract manifest metadata and AST/CST facts via Tree-sitter grammars plus an external extractor hook for any additional language.
3. **Native Toolchain Contract:** Compiler-only invariants remain enforced by each language's native compiler; `arch-check list` and `arch-check explain` report exact enforcement layers.

## Revisit When

- A language requires whole-program type resolution for a lint that neither Tree-sitter nor its native compiler can enforce.
- Anomaly publishes an official `tree-sitter-blood` crate on crates.io — replace `crates/tree-sitter-blood` per [`adr:vendored-blood-tree-sitter-ffi`](vendored-blood-tree-sitter-ffi.md).

## Trade-offs

| Dimension | Polyglot CLI + Extractors (Chosen) | Per-Language Checkers | Separate Off-the-Shelf Linters |
| :--- | :--- | :--- | :--- |
| Cross-language parity | Single pure lint engine | Chronic drift | Fragmented; no shared role IR |
| Adding a language | Add manifest + AST extractor | Rewrite all rules | Per-repo tool glue |
| Tier-0 & polyglot repos | First-class via `foundations/arch.toml` | Custom scripts | Ad-hoc wrappers |
| Type-level proofs | Delegated to Layer 3 compilers | Direct compiler APIs | Delegated to compilers |
