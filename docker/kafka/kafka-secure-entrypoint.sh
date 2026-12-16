#!/usr/bin/env bash
# Entrypoint for the single-node KRaft SASL_SSL (SCRAM-SHA-512) Kafka broker.
# Idempotently formats /var/lib/kafka/data with the configured SCRAM-SHA-512
# user when meta.properties is absent, then starts Kafka over SASL_SSL.
#
# Usage (inside kafka-secure container):
#   /scripts/entrypoint.sh
#
# Usage (with explicit credentials):
#   KAFKA_USERNAME=dream_kafka KAFKA_PASSWORD=dream_kafka_pass /scripts/entrypoint.sh

set -euo pipefail

CONFIG_FILE="/etc/kafka/server-secure.properties"
DATA_DIR="/var/lib/kafka/data"
CLUSTER_ID="${KAFKA_CLUSTER_ID:-MkU3OEVBNTcwNTJENDM2Qk}"
KAFKA_SECURE_PORT="${KAFKA_SECURE_PORT:-9093}"
KAFKA_USERNAME="${KAFKA_USERNAME:-dream_kafka}"
KAFKA_PASSWORD="${KAFKA_PASSWORD:-dream_kafka_pass}"
TLS_PASS="${KAFKA_TLS_PASSWORD:-dream_kafka_tls_pass}"

if [[ ! -f "${DATA_DIR}/meta.properties" ]]; then
  echo "Formatting Kafka secure KRaft storage with SCRAM-SHA-512 user..."
  /opt/kafka/bin/kafka-storage.sh format \
    --config "${CONFIG_FILE}" \
    --cluster-id "${CLUSTER_ID}" \
    --add-scram "SCRAM-SHA-512=[name=${KAFKA_USERNAME},password=${KAFKA_PASSWORD}]" \
    --ignore-formatted
fi

JAAS_CONFIG="org.apache.kafka.common.security.scram.ScramLoginModule required username=\"${KAFKA_USERNAME}\" password=\"${KAFKA_PASSWORD}\";"

exec /opt/kafka/bin/kafka-server-start.sh "${CONFIG_FILE}" \
  --override "advertised.listeners=SASL_SSL://localhost:${KAFKA_SECURE_PORT}" \
  --override "ssl.keystore.password=${TLS_PASS}" \
  --override "ssl.key.password=${TLS_PASS}" \
  --override "ssl.truststore.password=${TLS_PASS}" \
  --override "listener.name.sasl_ssl.scram-sha-512.sasl.jaas.config=${JAAS_CONFIG}"
