#!/usr/bin/env bash
# Verifies rustdoc generation with warnings denied, checks that packaged crate
# tarballs include embedded SQL migrations and README files, and runs
# `cargo publish --dry-run`.
#
# Usage:
#   ./scripts/package-check.sh
#   ./scripts/package-check.sh --allow-dirty

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

EXTRA_ARGS=()
if [[ "${1:-}" == "--allow-dirty" ]]; then
  EXTRA_ARGS+=(--allow-dirty)
fi

echo "==> Checking rustdoc (warnings denied)..."
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps

echo "==> Verifying README.md is included in all packaged crate file lists..."
LEAF_CRATES=(
  dreamwebkit-migrate
  dreamwebkit-email
  dreamwebkit-user
  dreamwebkit-stripe
  dreamwebkit-search
  dreamwebkit-cron
  dreamwebkit-redis
  dreamwebkit-storage
  dreamwebkit-kafka
  dreamwebkit-mqtt
)

for crate in "${LEAF_CRATES[@]}"; do
  FILES="$(cargo package --list -p "${crate}" "${EXTRA_ARGS[@]}")"
  echo "${FILES}" | grep -qE "^README\.md$"
done

ROOT_FILES="$(cargo package --list -p dreamwebkit "${EXTRA_ARGS[@]}")"
echo "${ROOT_FILES}" | grep -qE "^README\.md$"

echo "==> Verifying embedded SQL migrations are included in packaged file lists..."
USER_FILES="$(cargo package --list -p dreamwebkit-user "${EXTRA_ARGS[@]}")"
echo "${USER_FILES}" | grep -q "migrations/0001_create_users.sql"
echo "${USER_FILES}" | grep -q "migrations/0002_create_user_sessions.sql"
echo "${USER_FILES}" | grep -q "migrations/0003_create_password_reset_tokens.sql"

STRIPE_FILES="$(cargo package --list -p dreamwebkit-stripe "${EXTRA_ARGS[@]}")"
echo "${STRIPE_FILES}" | grep -q "migrations/0001_create_subscriptions.sql"

echo "==> Running workspace publish dry-run..."
cargo publish --workspace --dry-run "${EXTRA_ARGS[@]}"

echo "All packaging and publish dry-run checks passed."
