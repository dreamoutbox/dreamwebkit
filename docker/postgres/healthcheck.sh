#!/usr/bin/env bash
# Healthcheck script for the postgres Docker service.
# Verifies PostgreSQL readiness using pg_isready against the configured user and database.
#
# Usage (inside postgres container):
#   /scripts/healthcheck.sh
#
# Usage (standalone with pg_isready installed):
#   POSTGRES_USER=dream POSTGRES_DB=dream ./docker/postgres/healthcheck.sh

set -euo pipefail

pg_isready -U "${POSTGRES_USER:-dream}" -d "${POSTGRES_DB:-dream}"
