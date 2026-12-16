#!/usr/bin/env bash
# Generates any missing TLS certificates for local services, then starts
# development services (Postgres, Adminer, dev Elasticsearch, and TLS-secured
# Elasticsearch) via Docker Compose and waits until they are healthy.
#
# Usage:
#   ./scripts/compose-up.sh
#   ./scripts/compose-up.sh --no-wait

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

WAIT_FLAG="--wait"
if [[ $# -gt 0 ]]; then
  case "$1" in
    --no-wait)
      WAIT_FLAG=""
      ;;
    *)
      echo "Unknown option: $1" >&2
      echo "Usage: $0 [--no-wait]" >&2
      exit 1
      ;;
  esac
fi

ES_CERTS_DIR="${ROOT_DIR}/.certs/elasticsearch"
ES_CA_CERT="${ES_CERTS_DIR}/ca/ca.crt"
ES_NODE_CERT="${ES_CERTS_DIR}/elasticsearch-secure/elasticsearch-secure.crt"
ES_NODE_KEY="${ES_CERTS_DIR}/elasticsearch-secure/elasticsearch-secure.key"

mkdir -p "${ES_CERTS_DIR}"

if [[ ! -f "${ES_CA_CERT}" || ! -f "${ES_NODE_CERT}" || ! -f "${ES_NODE_KEY}" ]]; then
  # Ensure UID 1000 inside the one-shot container can write when host UID differs (e.g. CI).
  if [[ "$(id -u)" -ne 1000 ]]; then
    chmod 777 "${ES_CERTS_DIR}"
  fi

  docker run --rm --user 1000:1000 \
    -v "${ES_CERTS_DIR}:/certs" \
    -v "${ROOT_DIR}/docker/elasticsearch/setup-certs.sh:/scripts/setup-certs.sh:ro" \
    --entrypoint /scripts/setup-certs.sh \
    elasticsearch:9.4.10
fi

KAFKA_CERTS_DIR="${ROOT_DIR}/.certs/kafka"
KAFKA_CA_CERT="${KAFKA_CERTS_DIR}/ca/ca.crt"
KAFKA_KEYSTORE="${KAFKA_CERTS_DIR}/kafka-secure/kafka.keystore.p12"
KAFKA_TRUSTSTORE="${KAFKA_CERTS_DIR}/kafka-secure/kafka.truststore.p12"

mkdir -p "${KAFKA_CERTS_DIR}"

if [[ ! -f "${KAFKA_CA_CERT}" || ! -f "${KAFKA_KEYSTORE}" || ! -f "${KAFKA_TRUSTSTORE}" ]]; then
  if [[ "$(id -u)" -ne 1000 ]]; then
    chmod 777 "${KAFKA_CERTS_DIR}"
  fi

  docker run --rm --user 1000:1000 \
    -e "KAFKA_TLS_PASSWORD=${KAFKA_TLS_PASSWORD:-dream_kafka_tls_pass}" \
    -v "${KAFKA_CERTS_DIR}:/certs" \
    -v "${ROOT_DIR}/docker/kafka/setup-certs.sh:/scripts/setup-certs.sh:ro" \
    --entrypoint /scripts/setup-certs.sh \
    apache/kafka:3.9.0
fi

"${ROOT_DIR}/docker/mqtt/setup-secure.sh"

if [[ -n "${WAIT_FLAG}" ]]; then
  docker compose up -d --wait
  "${ROOT_DIR}/docker/rustfs/init-bucket.sh"
else
  docker compose up -d
fi
