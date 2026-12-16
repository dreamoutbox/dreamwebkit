#!/usr/bin/env bash
# Entrypoint for the single-node KRaft development Kafka broker.
# Idempotently formats /var/lib/kafka/data when meta.properties is absent, then
# starts Kafka with PLAINTEXT listener configuration.
#
# Usage (inside kafka container):
#   /scripts/entrypoint.sh
#
# Usage (with custom advertised port):
#   KAFKA_PORT=9092 /scripts/entrypoint.sh

set -euo pipefail

CONFIG_FILE="/etc/kafka/server-dev.properties"
DATA_DIR="/var/lib/kafka/data"
CLUSTER_ID="${KAFKA_CLUSTER_ID:-MkU3OEVBNTcwNTJENDM2Qk}"
KAFKA_PORT="${KAFKA_PORT:-9092}"

if [[ ! -f "${DATA_DIR}/meta.properties" ]]; then
  echo "Formatting Kafka dev KRaft storage..."
  /opt/kafka/bin/kafka-storage.sh format \
    --config "${CONFIG_FILE}" \
    --cluster-id "${CLUSTER_ID}" \
    --ignore-formatted
fi

exec /opt/kafka/bin/kafka-server-start.sh "${CONFIG_FILE}" \
  --override "advertised.listeners=PLAINTEXT://localhost:${KAFKA_PORT}"
