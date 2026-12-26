# `arch-check`

Standalone polyglot Clippy-style architectural lint checker for source code and manifests across Rust, TypeScript, Blood, Tier-0 flat repos, and polyglot workspaces — extensible to any language.

## Usage

```bash
arch-check check [path] [--format json] [-D|--deny LINT] [-W|--warn LINT] [-A|--allow LINT]
arch-check list [--lang rust|typescript|blood|generic] [--group GROUP]
arch-check explain <lint|group|all>
arch-check ambient [path]
arch-check fixtures <dir>
```

- **Clippy-style lint levels:** Every lint belongs to a group (`purity`, `safety`, `structure`, `hygiene`, `boundaries`, `dependencies`, `authority`) and defaults to `deny`. Override per-project in `foundations/arch.toml` (`[lints]`) or per-invocation via `-D` / `-W` / `-A` (including `all`, group names, and `-D warnings`).
- **Tier-0 & arbitrary languages:** Declare unit roles (or file-level splits) in `foundations/arch.toml`; register external extractors in `foundations/extractors.toml`.
- **Architecture & ADRs:** See [ARCHITECTURE.md](ARCHITECTURE.md), [`adr:polyglot-three-layer-engine`](docs/adr/polyglot-three-layer-engine.md), and [`adr:vendored-blood-tree-sitter-ffi`](docs/adr/vendored-blood-tree-sitter-ffi.md).
