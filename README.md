# `arch-check`

A standalone, polyglot architectural fitness-function checker with **full cross-language parity** for **Rust**, **TypeScript**, **Blood**, **Tier-0 flat repos**, **polyglot workspaces**, and **Markdown spec/ADR hubs** — and extensible to any language.

## Usage

```bash
# Check the current repository (or pass an explicit path)
arch-check check .
arch-check check /path/to/repo --format json

# Print every rule and its exact enforcement layer per language
arch-check list
arch-check list --lang rust

# Sync Rust per-crate clippy.toml ambient-authority disallow lists (F5.3)
arch-check ambient .

# Run negative fixtures proving every check catches violations (F7.4)
arch-check fixtures tests/fixtures
```

## GitHub Actions CI

```yaml
- uses: igouss/arch-check@v0.3.0
  with:
    run: check .
```

## Tier-0 Flat Repos & Arbitrary Languages (`foundations/arch.toml`)

Any repository—regardless of language or directory layout—can declare unit roles (or file-level splits in a flat repo) in `foundations/arch.toml`. Relative imports between Tier-0 units (`./...`, `../...`, `crate::...`, `super::...`) are resolved automatically so `F4.1` prevents pure `domain` files from importing `entry`/`shell` files:

```toml
tier = 0

[[unit]]
name = "my-plugin-core"
path = "."
language = "typescript"
role = "domain"
files = ["auth.ts"]
entry = ["auth.ts"]
max_pub_items = 12

[[unit]]
name = "my-plugin-shell"
path = "."
language = "typescript"
role = "entry"
files = ["server.ts", "plugin.ts"]
```

## Adding a New Language

1. Add a built-in extractor under `crates/cli/src/extract/` (or plug in an external command via `foundations/extractors.toml` that reads file JSON on stdin and emits `SourceFacts` JSON on stdout).
2. Add negative fixtures under `tests/fixtures/<lang>/<RULE>/` and run `arch-check fixtures tests/fixtures`.

## Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md) and [D1](docs/adr/D1-polyglot-three-layer-engine.md).
