#!/usr/bin/env sh
# Healthcheck script for the redis Docker service (Alpine-compatible POSIX sh).
# Verifies Redis readiness by authenticating and asserting a PONG reply to PING.
#
# Usage (inside redis container):
#   /scripts/healthcheck.sh
#
# Usage (standalone with redis-cli installed):
#   REDIS_PASSWORD=dream_redis_pass ./docker/redis/healthcheck.sh

set -eu

response="$(REDISCLI_AUTH="${REDIS_PASSWORD:-dream_redis_pass}" redis-cli -h 127.0.0.1 ping)"
[ "${response}" = "PONG" ]
