# `arch-check`

Standalone polyglot architectural fitness checker for Rust, TypeScript, Blood, Tier-0 flat repos, polyglot workspaces, and Markdown spec/ADR hubs — extensible to any language.

## Usage

```bash
arch-check check [path] [--format json]
arch-check list [--lang rust|typescript|blood|generic]
arch-check ambient [path]
arch-check fixtures <dir>
```

- **Tier-0 & arbitrary languages:** Declare unit roles (or file-level splits) in `foundations/arch.toml`; register external extractors in `foundations/extractors.toml`.
- **Architecture & ADRs:** See [ARCHITECTURE.md](ARCHITECTURE.md), [D1](docs/adr/D1-polyglot-three-layer-engine.md), and [D2](docs/adr/D2-vendored-blood-tree-sitter-ffi.md).
