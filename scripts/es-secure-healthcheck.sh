#!/usr/bin/env bash
# Healthcheck script for the TLS-enabled elasticsearch-secure Docker service.
# Verifies HTTPS connectivity using the generated CA certificate and elastic credentials.
#
# Usage (inside elasticsearch-secure container):
#   /scripts/es-secure-healthcheck.sh
#
# Usage (standalone):
#   ELASTIC_PASSWORD=dream_elastic_pass CA_CERT=.certs/elasticsearch/ca/ca.crt \
#     ES_URL=https://localhost:9201 ./scripts/es-secure-healthcheck.sh

set -euo pipefail

ES_URL="${ES_URL:-https://localhost:9200}"
CA_CERT="${CA_CERT:-/usr/share/elasticsearch/config/certs/ca/ca.crt}"
ELASTIC_USER="${ELASTIC_USER:-elastic}"
ELASTIC_PASSWORD="${ELASTIC_PASSWORD:?ELASTIC_PASSWORD must be set}"

curl -sf \
  --cacert "${CA_CERT}" \
  -u "${ELASTIC_USER}:${ELASTIC_PASSWORD}" \
  "${ES_URL}/" >/dev/null
