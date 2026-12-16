#!/usr/bin/env bash
# Idempotently creates the configured S3 bucket on the local RustFS service
# using an AWS Signature Version 4 PUT Bucket request via curl and openssl.
#
# Usage:
#   ./docker/rustfs/init-bucket.sh
#   STORAGE_BUCKET=uploads STORAGE_ENDPOINT=http://localhost:9000 ./docker/rustfs/init-bucket.sh

set -euo pipefail

ENDPOINT="${STORAGE_ENDPOINT:-http://localhost:9000}"
ENDPOINT="${ENDPOINT%/}"
REGION="${STORAGE_REGION:-us-east-1}"
BUCKET="${STORAGE_BUCKET:-dreamwebkit}"
ACCESS_KEY="${RUSTFS_ACCESS_KEY:-rustfs}"
SECRET_KEY="${RUSTFS_SECRET_KEY:-dream_rustfs_pass}"

HOST="${ENDPOINT#http://}"
HOST="${HOST#https://}"
HOST="${HOST%%/*}"

hmac_sha256_hex() {
  local key_hex="$1"
  local data="$2"
  printf '%s' "${data}" | openssl dgst -sha256 -mac HMAC -macopt "hexkey:${key_hex}" -binary | od -An -tx1 | tr -d ' \n'
}

sha256_hex() {
  printf '%s' "$1" | openssl dgst -sha256 -binary | od -An -tx1 | tr -d ' \n'
}

create_bucket() {
  local amz_date date_stamp payload_hash canonical_uri canonical_headers signed_headers canonical_request
  local credential_scope string_to_sign k_secret k_date k_region k_service k_signing signature auth_header

  amz_date="$(date -u +%Y%m%dT%H%M%SZ)"
  date_stamp="${amz_date:0:8}"
  payload_hash="$(sha256_hex "")"
  canonical_uri="/${BUCKET}"
  canonical_headers=$'host:'"${HOST}"$'\nx-amz-content-sha256:'"${payload_hash}"$'\nx-amz-date:'"${amz_date}"$'\n'
  signed_headers="host;x-amz-content-sha256;x-amz-date"

  canonical_request="PUT
${canonical_uri}

${canonical_headers}
${signed_headers}
${payload_hash}"

  credential_scope="${date_stamp}/${REGION}/s3/aws4_request"
  string_to_sign="AWS4-HMAC-SHA256
${amz_date}
${credential_scope}
$(sha256_hex "${canonical_request}")"

  k_secret="$(printf '%s' "AWS4${SECRET_KEY}" | od -An -tx1 | tr -d ' \n')"
  k_date="$(hmac_sha256_hex "${k_secret}" "${date_stamp}")"
  k_region="$(hmac_sha256_hex "${k_date}" "${REGION}")"
  k_service="$(hmac_sha256_hex "${k_region}" "s3")"
  k_signing="$(hmac_sha256_hex "${k_service}" "aws4_request")"
  signature="$(hmac_sha256_hex "${k_signing}" "${string_to_sign}")"

  auth_header="AWS4-HMAC-SHA256 Credential=${ACCESS_KEY}/${credential_scope}, SignedHeaders=${signed_headers}, Signature=${signature}"

  local body_file status
  body_file="$(mktemp)"
  trap 'rm -f "${body_file}"' RETURN

  status="$(curl -sS -o "${body_file}" -w "%{http_code}" -X PUT \
    -H "Host: ${HOST}" \
    -H "x-amz-content-sha256: ${payload_hash}" \
    -H "x-amz-date: ${amz_date}" \
    -H "Authorization: ${auth_header}" \
    "${ENDPOINT}/${BUCKET}")"

  case "${status}" in
    200|201)
      echo "Bucket '${BUCKET}' created at ${ENDPOINT}"
      return 0
      ;;
    409)
      if grep -qE "BucketAlreadyOwnedByYou|BucketAlreadyExists" "${body_file}"; then
        echo "Bucket '${BUCKET}' already exists at ${ENDPOINT}"
        return 0
      fi
      ;;
  esac

  echo "Failed to create bucket '${BUCKET}' at ${ENDPOINT} (HTTP ${status}):" >&2
  cat "${body_file}" >&2
  return 1
}

create_bucket
