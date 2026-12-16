#!/usr/bin/env bash
# Runs rustfmt check and clippy across all workspace crates with warnings denied.
#
# Usage:
#   ./scripts/lint.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit-email --no-default-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit-user --no-default-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit-stripe --no-default-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit-cron --no-default-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit-redis --no-default-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit-redis --all-features --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features redis --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features "redis,axum" --all-targets -- -D warnings
cargo clippy -p dreamwebkit-storage --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features storage --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features "storage,axum" --all-targets -- -D warnings
cargo clippy -p dreamwebkit-kafka --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features kafka --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features "kafka,axum" --all-targets -- -D warnings
cargo clippy -p dreamwebkit-mqtt --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features mqtt --all-targets -- -D warnings
cargo clippy -p dreamwebkit --no-default-features --features "mqtt,axum" --all-targets -- -D warnings
