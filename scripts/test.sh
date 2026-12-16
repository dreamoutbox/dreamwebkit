#!/usr/bin/env bash
# Runs the test suite via cargo-nextest (serially, fail-fast) across feature
# combinations, followed by doctests.
#
# Usage:
#   ./scripts/test.sh
#   DATABASE_URL=postgres://dream:dream@localhost:5432/dream ./scripts/test.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

NEXTEST_ARGS=(nextest run --test-threads 1 --fail-fast --no-tests=pass)

cargo "${NEXTEST_ARGS[@]}" --no-default-features
cargo "${NEXTEST_ARGS[@]}" --no-default-features --features user
cargo "${NEXTEST_ARGS[@]}" --features user
cargo "${NEXTEST_ARGS[@]}" --features "user,smtp"
cargo "${NEXTEST_ARGS[@]}" --no-default-features --features stripe
cargo "${NEXTEST_ARGS[@]}" --features stripe
cargo "${NEXTEST_ARGS[@]}" --features subscription
cargo "${NEXTEST_ARGS[@]}" --features search
cargo "${NEXTEST_ARGS[@]}" --all-features
cargo test --doc --all-features
