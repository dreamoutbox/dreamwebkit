#!/usr/bin/env bash
# Starts local development services (Postgres, Adminer, dev Elasticsearch, and
# TLS-secured Elasticsearch) via Docker Compose and waits until they are healthy.
#
# Usage:
#   ./scripts/compose-up.sh
#   ./scripts/compose-up.sh --no-wait

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

mkdir -p .certs/elasticsearch

if [[ "${1:-}" == "--no-wait" ]]; then
  docker compose up -d
else
  docker compose up -d --wait
fi
