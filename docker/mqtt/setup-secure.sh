#!/usr/bin/env bash
# Idempotently generates self-signed CA, broker TLS certificate/key, and Mosquitto
# password file for the mosquitto-secure Docker service under .certs/mqtt/.
#
# Usage:
#   ./docker/mqtt/setup-secure.sh
#   MQTT_USERNAME=myuser MQTT_PASSWORD=mypass ./docker/mqtt/setup-secure.sh
#   CERTS_DIR=/tmp/mqtt-certs ./docker/mqtt/setup-secure.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"

CERTS_DIR="${CERTS_DIR:-${ROOT_DIR}/.certs/mqtt}"
CA_DIR="${CERTS_DIR}/ca"
NODE_DIR="${CERTS_DIR}/mosquitto-secure"

CA_CERT="${CA_DIR}/ca.crt"
CA_KEY="${CA_DIR}/ca.key"
BROKER_CERT="${NODE_DIR}/mosquitto-secure.crt"
BROKER_KEY="${NODE_DIR}/mosquitto-secure.key"
PASSWD_FILE="${CERTS_DIR}/passwd"

MQTT_USERNAME="${MQTT_USERNAME:-dream}"
MQTT_PASSWORD="${MQTT_PASSWORD:-dream_mqtt_pass}"
MOSQUITTO_IMAGE="${MOSQUITTO_IMAGE:-eclipse-mosquitto:2.0.21}"

if [[ -f "${CA_CERT}" && -f "${BROKER_CERT}" && -f "${BROKER_KEY}" && -f "${PASSWD_FILE}" ]]; then
  echo "MQTT certs and passwd already exist in ${CERTS_DIR}; skipping generation."
  exit 0
fi

if ! command -v openssl >/dev/null 2>&1; then
  echo "openssl is required to generate MQTT TLS certificates." >&2
  exit 1
fi

mkdir -p "${CA_DIR}" "${NODE_DIR}"
chmod 0755 "${CERTS_DIR}" "${CA_DIR}" "${NODE_DIR}"

if [[ ! -f "${CA_CERT}" || ! -f "${CA_KEY}" ]]; then
  echo "Generating MQTT CA certificate..."
  openssl genrsa -out "${CA_KEY}" 4096
  openssl req -x509 -new -nodes \
    -key "${CA_KEY}" \
    -sha256 \
    -days 3650 \
    -subj "/CN=dreamwebkit-mqtt-ca" \
    -out "${CA_CERT}"
fi

if [[ ! -f "${BROKER_CERT}" || ! -f "${BROKER_KEY}" ]]; then
  echo "Generating broker TLS certificate for mosquitto-secure..."
  openssl genrsa -out "${BROKER_KEY}" 2048
  openssl req -new \
    -key "${BROKER_KEY}" \
    -subj "/CN=mosquitto-secure" \
    -out "${NODE_DIR}/mosquitto-secure.csr"

  cat > "${NODE_DIR}/ext.cnf" <<'EOF'
basicConstraints=CA:FALSE
keyUsage=digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth,clientAuth
subjectAltName=DNS:mosquitto-secure,DNS:localhost,IP:127.0.0.1
EOF

  openssl x509 -req \
    -in "${NODE_DIR}/mosquitto-secure.csr" \
    -CA "${CA_CERT}" \
    -CAkey "${CA_KEY}" \
    -CAcreateserial \
    -out "${BROKER_CERT}" \
    -days 3650 \
    -sha256 \
    -extfile "${NODE_DIR}/ext.cnf"

  rm -f "${NODE_DIR}/mosquitto-secure.csr" "${NODE_DIR}/ext.cnf" "${CA_DIR}/ca.srl"
fi

echo "Generating Mosquitto password file..."
docker run --rm \
  -v "${CERTS_DIR}:/certs" \
  "${MOSQUITTO_IMAGE}" \
  mosquitto_passwd -b -c /certs/passwd "${MQTT_USERNAME}" "${MQTT_PASSWORD}"

# Ensure mosquitto (uid/gid 1883) can read key and passwd without world-readable warnings.
chmod 0644 "${CA_CERT}" "${BROKER_CERT}"
chmod 0600 "${CA_KEY}"
docker run --rm \
  -v "${CERTS_DIR}:/certs" \
  "${MOSQUITTO_IMAGE}" \
  chown 1883:1883 /certs/passwd /certs/mosquitto-secure/mosquitto-secure.key
docker run --rm \
  -v "${CERTS_DIR}:/certs" \
  "${MOSQUITTO_IMAGE}" \
  chmod 0600 /certs/passwd /certs/mosquitto-secure/mosquitto-secure.key

echo "MQTT secure artifacts generated successfully in ${CERTS_DIR}."
