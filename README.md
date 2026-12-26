# `arch-check`

Standalone polyglot Clippy-style architectural graph checker for unit metadata, role-matrix dependencies, and workspace structure across Rust, TypeScript, Tier-0 repos, and polyglot workspaces. Source-level checks live in native static analysis tools (`rustc`, `clippy`/`clippy.toml`, `tsc`, `biome`, `dependency-cruiser`).

## Usage

```bash
arch-check check [path] [--format json] [-D|--deny LINT] [-W|--warn LINT] [-A|--allow LINT]
arch-check list [--lang rust|typescript|all] [--group GROUP]
arch-check explain <lint|group|all>
```

- **Clippy-style lint levels:** Every lint belongs to a group (`structure`, `dependencies`) and defaults to `deny`. Override per-project in `foundations/arch.toml` (`[lints]`) or per-invocation via `-D` / `-W` / `-A` (including `all`, group names, and `-D warnings`).
- **Tier-0 & polyglot repos:** Declare unit roles and dependencies in `foundations/arch.toml`.
- **Architecture & ADRs:** See [ARCHITECTURE.md](ARCHITECTURE.md) and [`adr:polyglot-three-layer-engine`](docs/adr/polyglot-three-layer-engine.md).
