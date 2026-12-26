set shell := ["bash", "-euo", "pipefail", "-c"]

default: check

# Fast checks: clippy + self-check + fixture parity suite
check:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run -p arch-check -- check .
    cargo run -p arch-check -- fixtures tests/fixtures

# Print exact rules and per-language enforcement layers
check-list:
    cargo run -p arch-check -- list

# Sync per-crate clippy.toml ambient-authority disallow lists (arch::ungranted_ambient_authority)
ambient:
    cargo run -p arch-check -- ambient .

# Full branch gate
gate: check
    cargo test --workspace
