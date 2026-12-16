#!/usr/bin/env bash
# Generates self-signed CA, PKCS12 broker keystore, and PKCS12 truststore for
# the kafka-secure Docker service if they do not already exist under /certs.
#
# Usage (via one-shot container from scripts/compose-up.sh):
#   docker run --rm --user 1000:1000 \
#     -v "${PWD}/.certs/kafka:/certs" \
#     -v "${PWD}/docker/kafka/setup-certs.sh:/scripts/setup-certs.sh:ro" \
#     --entrypoint /scripts/setup-certs.sh \
#     apache/kafka:3.9.0
#
# Usage (standalone with custom output directory):
#   CERTS_DIR=/tmp/kafka-certs ./docker/kafka/setup-certs.sh

set -euo pipefail

CERTS_DIR="${CERTS_DIR:-/certs}"
TLS_PASS="${KAFKA_TLS_PASSWORD:-dream_kafka_tls_pass}"
CA_DIR="${CERTS_DIR}/ca"
NODE_DIR="${CERTS_DIR}/kafka-secure"

CA_CERT="${CA_DIR}/ca.crt"
CA_KEY="${CA_DIR}/ca.key"
KEYSTORE="${NODE_DIR}/kafka.keystore.p12"
TRUSTSTORE="${NODE_DIR}/kafka.truststore.p12"

if [[ -f "${CA_CERT}" && -f "${KEYSTORE}" && -f "${TRUSTSTORE}" ]]; then
  echo "Kafka certificates already exist in ${CERTS_DIR}; skipping generation."
  exit 0
fi

mkdir -p "${CA_DIR}" "${NODE_DIR}"

echo "Generating Kafka CA certificate..."
openssl genrsa -out "${CA_KEY}" 4096
openssl req -x509 -new -nodes \
  -key "${CA_KEY}" \
  -sha256 \
  -days 3650 \
  -subj "/CN=dreamwebkit-kafka-ca" \
  -out "${CA_CERT}"

echo "Generating broker certificate for kafka-secure..."
openssl genrsa -out "${NODE_DIR}/kafka-secure.key" 2048
openssl req -new \
  -key "${NODE_DIR}/kafka-secure.key" \
  -subj "/CN=kafka-secure" \
  -out "${NODE_DIR}/kafka-secure.csr"

cat > "${NODE_DIR}/ext.cnf" <<'EOF'
basicConstraints=CA:FALSE
keyUsage=digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth,clientAuth
subjectAltName=DNS:kafka-secure,DNS:localhost,IP:127.0.0.1
EOF

openssl x509 -req \
  -in "${NODE_DIR}/kafka-secure.csr" \
  -CA "${CA_CERT}" \
  -CAkey "${CA_KEY}" \
  -CAcreateserial \
  -out "${NODE_DIR}/kafka-secure.crt" \
  -days 3650 \
  -sha256 \
  -extfile "${NODE_DIR}/ext.cnf"

openssl pkcs12 -export \
  -in "${NODE_DIR}/kafka-secure.crt" \
  -inkey "${NODE_DIR}/kafka-secure.key" \
  -certfile "${CA_CERT}" \
  -name kafka-secure \
  -out "${KEYSTORE}" \
  -passout "pass:${TLS_PASS}"

rm -f "${TRUSTSTORE}"
keytool -importcert -noprompt \
  -alias caroot \
  -file "${CA_CERT}" \
  -keystore "${TRUSTSTORE}" \
  -storetype PKCS12 \
  -storepass "${TLS_PASS}"

rm -f "${NODE_DIR}/kafka-secure.csr" "${NODE_DIR}/ext.cnf" "${CA_DIR}/ca.srl"

chmod 644 "${CA_CERT}" "${NODE_DIR}/kafka-secure.crt" "${KEYSTORE}" "${TRUSTSTORE}"
chmod 600 "${CA_KEY}" "${NODE_DIR}/kafka-secure.key"

echo "Kafka certificates generated successfully in ${CERTS_DIR}."
