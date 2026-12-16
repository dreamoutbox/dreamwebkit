#!/usr/bin/env bash
# Stops local development Docker Compose services. Pass --volumes to also remove
# persisted database and Elasticsearch volumes.
#
# Usage:
#   ./scripts/compose-down.sh
#   ./scripts/compose-down.sh --volumes

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

if [[ "${1:-}" == "--volumes" ]]; then
  docker compose down -v
else
  docker compose down
fi
