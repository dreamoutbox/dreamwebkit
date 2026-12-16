#!/usr/bin/env bash
# Generates self-signed CA and node TLS certificates for the elasticsearch-secure
# Docker service if they do not already exist under /certs.
#
# Usage (via one-shot container from scripts/compose-up.sh):
#   docker run --rm --user 1000:1000 \
#     -v "${PWD}/.certs/elasticsearch:/certs" \
#     -v "${PWD}/docker/elasticsearch/setup-certs.sh:/scripts/setup-certs.sh:ro" \
#     --entrypoint /scripts/setup-certs.sh \
#     elasticsearch:9.4.10
#
# Usage (standalone inside an Elasticsearch container with custom output dir):
#   CERTS_DIR=/certs /scripts/setup-certs.sh

set -euo pipefail

CERTS_DIR="${CERTS_DIR:-/certs}"
CA_DIR="${CERTS_DIR}/ca"
NODE_DIR="${CERTS_DIR}/elasticsearch-secure"

if [[ -f "${CA_DIR}/ca.crt" && -f "${NODE_DIR}/elasticsearch-secure.crt" && -f "${NODE_DIR}/elasticsearch-secure.key" ]]; then
  echo "Certificates already exist in ${CERTS_DIR}; skipping generation."
  exit 0
fi

mkdir -p "${CERTS_DIR}"

echo "Generating CA certificate..."
bin/elasticsearch-certutil ca --silent --pem --out "${CERTS_DIR}/ca.zip"
unzip -qo "${CERTS_DIR}/ca.zip" -d "${CERTS_DIR}"
rm -f "${CERTS_DIR}/ca.zip"

echo "Generating node certificate for elasticsearch-secure..."
bin/elasticsearch-certutil cert \
  --silent \
  --pem \
  --ca-cert "${CA_DIR}/ca.crt" \
  --ca-key "${CA_DIR}/ca.key" \
  --name elasticsearch-secure \
  --dns elasticsearch-secure,localhost \
  --ip 127.0.0.1 \
  --out "${CERTS_DIR}/node.zip"
unzip -qo "${CERTS_DIR}/node.zip" -d "${CERTS_DIR}"
rm -f "${CERTS_DIR}/node.zip"

chmod 644 "${CA_DIR}/ca.crt" "${NODE_DIR}/elasticsearch-secure.crt"
chmod 600 "${CA_DIR}/ca.key" "${NODE_DIR}/elasticsearch-secure.key"

echo "Certificates generated successfully in ${CERTS_DIR}."
