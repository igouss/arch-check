# Architecture — `arch-check`

Polyglot Clippy-style workspace architecture checker for unit metadata, role-matrix dependency graphs, and layout structure. Source-level static analysis is delegated to each language's native compiler/linter stack; exact lints and rules are discovered from `arch-check list` and repository configs, and architecture enforcement remains continuous WIP as this greenfield stack evolves.

## Shape

1. **`crates/core` (`domain`, `#![no_std]`):** Normalized manifest/unit-graph IR and Clippy-style lint engine (named lints, groups, `deny`/`warn`/`allow` levels, explanations).
2. **`crates/cli` (`entry`):** Manifest/structure scanners, `[lints]` config loader, and CLI subcommands (`check`, `list`, `explain`).

## ADRs

- [`adr:polyglot-three-layer-engine`](docs/adr/polyglot-three-layer-engine.md)
