#!/usr/bin/env bash
# Builds all workspace crates and umbrella crate feature combinations.
#
# Usage:
#   ./scripts/build.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

cargo check --workspace --all-targets --all-features
cargo check -p dreamwebkit --no-default-features
cargo check -p dreamwebkit --no-default-features --features email
cargo check -p dreamwebkit --no-default-features --features smtp
cargo check -p dreamwebkit --no-default-features --features user
cargo check -p dreamwebkit --features "user,smtp"
cargo check -p dreamwebkit --no-default-features --features stripe
cargo check -p dreamwebkit --features subscription
cargo check -p dreamwebkit --features search
cargo check -p dreamwebkit --no-default-features --features cron
cargo check -p dreamwebkit --no-default-features --features redis
cargo check -p dreamwebkit --no-default-features --features "redis,axum"
cargo check -p dreamwebkit --no-default-features --features storage
cargo check -p dreamwebkit --no-default-features --features "storage,axum"
cargo check -p dreamwebkit --no-default-features --features kafka
cargo check -p dreamwebkit --no-default-features --features "kafka,axum"
cargo check -p dreamwebkit --no-default-features --features mqtt
cargo check -p dreamwebkit --no-default-features --features "mqtt,axum"
cargo check -p dreamwebkit-email --no-default-features
cargo check -p dreamwebkit-email --all-features
cargo check -p dreamwebkit-user --no-default-features
cargo check -p dreamwebkit-stripe --no-default-features
cargo check -p dreamwebkit-search
cargo check -p dreamwebkit-cron
cargo check -p dreamwebkit-redis --no-default-features
cargo check -p dreamwebkit-redis --all-features
cargo check -p dreamwebkit-storage
cargo check -p dreamwebkit-kafka
cargo check -p dreamwebkit-mqtt
cargo check -p dreamwebkit-migrate
