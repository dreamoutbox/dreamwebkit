#!/usr/bin/env bash
# Healthcheck script for the development PLAINTEXT Kafka Docker service.
#
# Usage (inside kafka container):
#   /scripts/healthcheck.sh
#
# Usage (custom bootstrap server):
#   KAFKA_BOOTSTRAP=localhost:9092 ./docker/kafka/healthcheck.sh

set -euo pipefail

BOOTSTRAP="${KAFKA_BOOTSTRAP:-localhost:9092}"

/opt/kafka/bin/kafka-broker-api-versions.sh \
  --bootstrap-server "${BOOTSTRAP}" >/dev/null 2>&1
