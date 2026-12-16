#!/bin/sh
# Healthcheck script for the TLS + username/password mosquitto-secure MQTT broker.
#
# Usage (inside mosquitto-secure container):
#   /scripts/healthcheck.sh
#
# Usage (with explicit credentials and CA cert):
#   MQTT_USERNAME=dream MQTT_PASSWORD=dream_mqtt_pass MQTT_CA_CERT=.certs/mqtt/ca/ca.crt ./docker/mqtt/healthcheck-secure.sh

set -eu

PORT="${MQTT_SECURE_PORT:-8883}"
USERNAME="${MQTT_USERNAME:-dream}"
PASSWORD="${MQTT_PASSWORD:-dream_mqtt_pass}"
CA_CERT="${MQTT_CA_CERT:-/mosquitto/certs/ca/ca.crt}"

mosquitto_pub \
  -h localhost \
  -p "${PORT}" \
  --cafile "${CA_CERT}" \
  -u "${USERNAME}" \
  -P "${PASSWORD}" \
  -t "dreamwebkit/healthcheck" \
  -m "ok" \
  -q 0 >/dev/null 2>&1
