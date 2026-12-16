#!/usr/bin/env bash
# Tears down local Docker Compose services and volumes, optionally removes
# generated TLS certificates, and optionally brings services back up.
#
# Usage:
#   ./scripts/compose-reset.sh
#   ./scripts/compose-reset.sh --yes
#   ./scripts/compose-reset.sh --yes --certs --up

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

AUTO_YES=false
REMOVE_CERTS=false
BRING_UP=false

usage() {
  cat <<EOF
Usage: $0 [--yes] [--certs] [--up]

Options:
  --yes     Skip the confirmation prompt
  --certs   Also remove ./.certs/ before optional --up
  --up      Run ./scripts/compose-up.sh after resetting
  -h,--help Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --yes)
      AUTO_YES=true
      shift
      ;;
    --certs)
      REMOVE_CERTS=true
      shift
      ;;
    --up)
      BRING_UP=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ "${AUTO_YES}" == false ]]; then
  read -r -p "This will stop containers and remove Docker volumes. Continue? [y/N] " reply
  case "${reply}" in
    [yY]|[yY][eE][sS]) ;;
    *)
      echo "Aborted."
      exit 0
      ;;
  esac
fi

docker compose down -v --remove-orphans

if [[ "${REMOVE_CERTS}" == true ]]; then
  rm -rf "${ROOT_DIR}/.certs"
fi

if [[ "${BRING_UP}" == true ]]; then
  "${SCRIPT_DIR}/compose-up.sh"
fi
