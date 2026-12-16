#!/usr/bin/env bash
# Runs the workspace test suite via cargo-nextest (serially, fail-fast) across
# member crates and umbrella feature combinations, followed by doctests.
#
# Usage:
#   ./scripts/test.sh
#   DATABASE_URL=postgres://dream:dream@localhost:5432/dream ./scripts/test.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

NEXTEST_ARGS=(nextest run --test-threads 1 --fail-fast --no-tests=pass)

cargo "${NEXTEST_ARGS[@]}" --workspace --all-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit --no-default-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-email --no-default-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-user --no-default-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-stripe --no-default-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-cron --no-default-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-redis --no-default-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-redis --all-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-storage --all-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-kafka --all-features
cargo "${NEXTEST_ARGS[@]}" -p dreamwebkit-mqtt --all-features
cargo test --doc --workspace --all-features
