# Agent Instructions — `igouss/arch-check`

- **Tier:** 1 (Rust workspace: `#![no_std]` pure domain core `crates/core` + thin CLI/extractor entry `crates/cli`).
- **Rule of truth:** `crates/core` holds every architecture rule in pure, deterministic Rust with zero filesystem/OS I/O. Language-specific manifest and AST extraction lives exclusively in `crates/cli`.
- **Parsers over regexes:** Use real parsers (`tree-sitter`, `toml`, `serde_json`, structured lexers) — never scrape source code with regexes.
- **Verification:** Run `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo run -p arch-check -- check .` before finishing.
- **ADRs:** Never mark an ADR `Status: Accepted` without explicit user approval.
