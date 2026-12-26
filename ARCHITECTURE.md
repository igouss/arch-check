# Architecture — `arch-check`

Polyglot Clippy-style workspace architecture checker for unit metadata, role-matrix dependency graphs, and layout structure across Rust, TypeScript, and Tier-0 repos. Source-level static analysis (safety, purity, suppressions, disallowed APIs/subprocesses) is delegated to native language tools (`rustc`/`clippy`/`clippy.toml` for Rust; `tsc`/`biome`/`dependency-cruiser` for TypeScript).

## Shape

1. **`crates/core` (`domain`, `#![no_std]`):** Normalized manifest/unit-graph IR and Clippy-style lint engine (named lints, groups, `deny`/`warn`/`allow` levels, explanations).
2. **`crates/cli` (`entry`):** Manifest/structure scanners (`Cargo.toml`, `package.json`, `foundations/arch.toml`, `foundations/domain-deps.txt`), `[lints]` config loader, and CLI subcommands (`check`, `list`, `explain`).

## ADRs

- [`adr:polyglot-three-layer-engine`](docs/adr/polyglot-three-layer-engine.md)
