# Architecture — `arch-check`

Polyglot Clippy-style architectural lint checker operating exclusively on source code and manifests across Rust, TypeScript, and Tier-0 repos.

## Shape

1. **`crates/core` (`domain`, `#![no_std]`):** Normalized source/manifest IR and Clippy-style lint engine (named lints, groups, `deny`/`warn`/`allow` levels, explanations).
2. **`crates/cli` (`entry`):** Manifest scanners, Tree-sitter fact extractors (Rust and TypeScript), `[lints]` config loader, and CLI subcommands (`check`, `list`, `explain`).

## ADRs

- [`adr:polyglot-three-layer-engine`](docs/adr/polyglot-three-layer-engine.md)
