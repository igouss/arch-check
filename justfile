set shell := ["bash", "-euo", "pipefail", "-c"]

default: check

# Fast checks: clippy + self-check
check:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo run -p arch-check -- check .

# Print exact rules and per-language enforcement layers
check-list:
    cargo run -p arch-check -- list

# Full branch gate
gate: check
    cargo test --workspace
