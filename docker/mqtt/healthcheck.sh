#!/bin/sh
# Healthcheck script for the development plaintext Mosquitto MQTT broker.
#
# Usage (inside mosquitto container):
#   /scripts/healthcheck.sh
#
# Usage (custom port):
#   MQTT_PORT=1883 ./docker/mqtt/healthcheck.sh

set -eu

PORT="${MQTT_PORT:-1883}"

mosquitto_pub \
  -h localhost \
  -p "${PORT}" \
  -t "dreamwebkit/healthcheck" \
  -m "ok" \
  -q 0 >/dev/null 2>&1
