#!/usr/bin/env bash
# Builds dreamwebkit across key feature combinations to verify feature gating.
#
# Usage:
#   ./scripts/build.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

cargo check --no-default-features
cargo check
cargo check --no-default-features --features user
cargo check --features user
cargo check --features "user,smtp"
cargo check --no-default-features --features stripe
cargo check --features stripe
cargo check --features subscription
cargo check --no-default-features --features search
cargo check --features search
cargo check --all-features --all-targets
