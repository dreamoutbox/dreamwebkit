#!/usr/bin/env bash
# Healthcheck script for the SASL_SSL (SCRAM-SHA-512) kafka-secure Docker service.
#
# Usage (inside kafka-secure container):
#   /scripts/healthcheck.sh
#
# Usage (with explicit credentials):
#   KAFKA_USERNAME=dream_kafka KAFKA_PASSWORD=dream_kafka_pass ./docker/kafka/healthcheck-secure.sh

set -euo pipefail

BOOTSTRAP="${KAFKA_SECURE_BOOTSTRAP:-localhost:9093}"
KAFKA_USERNAME="${KAFKA_USERNAME:-dream_kafka}"
KAFKA_PASSWORD="${KAFKA_PASSWORD:-dream_kafka_pass}"
TLS_PASS="${KAFKA_TLS_PASSWORD:-dream_kafka_tls_pass}"
TRUSTSTORE="${KAFKA_TRUSTSTORE:-/etc/kafka/certs/kafka-secure/kafka.truststore.p12}"

CLIENT_PROPS="$(mktemp /tmp/kafka-healthcheck.XXXXXX)"
trap 'rm -f "${CLIENT_PROPS}"' EXIT
chmod 600 "${CLIENT_PROPS}"

cat > "${CLIENT_PROPS}" <<EOF
security.protocol=SASL_SSL
sasl.mechanism=SCRAM-SHA-512
sasl.jaas.config=org.apache.kafka.common.security.scram.ScramLoginModule required username="${KAFKA_USERNAME}" password="${KAFKA_PASSWORD}";
ssl.truststore.location=${TRUSTSTORE}
ssl.truststore.password=${TLS_PASS}
ssl.truststore.type=PKCS12
EOF

/opt/kafka/bin/kafka-broker-api-versions.sh \
  --bootstrap-server "${BOOTSTRAP}" \
  --command-config "${CLIENT_PROPS}" >/dev/null 2>&1
