#!/usr/bin/env bash
# Runs rustfmt check and clippy across feature combinations with warnings denied.
#
# Usage:
#   ./scripts/lint.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

cargo fmt --all -- --check
cargo clippy --no-default-features --all-targets -- -D warnings
cargo clippy --features user --all-targets -- -D warnings
cargo clippy --features stripe --all-targets -- -D warnings
cargo clippy --features subscription --all-targets -- -D warnings
cargo clippy --features search --all-targets -- -D warnings
cargo clippy --all-features --all-targets -- -D warnings
