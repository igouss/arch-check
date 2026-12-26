# Agent Instructions — `igouss/arch-check`

- **Tier:** 1 (Rust workspace: `#![no_std]` pure domain core `crates/core` + thin CLI/scanner entry `crates/cli`).
- **Rule of truth:** `crates/core` holds every architecture rule in pure, deterministic Rust with zero filesystem/OS I/O. Manifest and structure scanning lives exclusively in `crates/cli`.
- **Use native static analysis tools:** Delegate source-level lints to native Rust (`rustc`, `clippy`, `clippy.toml`) and TypeScript (`tsc`, `biome`, `dependency-cruiser`) tools; keep `arch-check` focused on workspace manifest, role-matrix dependency graph, and structure checks using real parsers (`toml`, `serde_json`).
- **Verification:** Run `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo run -p arch-check -- check .` before finishing.
- **ADRs:** Never mark an ADR `Status: Accepted` without explicit user approval.
