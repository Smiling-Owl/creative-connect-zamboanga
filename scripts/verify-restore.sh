#!/usr/bin/env bash
set -euo pipefail

# Restores a pg_dump custom-format archive into a temporary scratch database
# and verifies core JUNTO tables (`creative_records`, `audit_events`) are readable.
# Usage: ADMIN_DATABASE_URL=postgres://user:pass@host:5432/postgres ./scripts/verify-restore.sh <dump_file>

DUMP_FILE="${1:-}"
if [[ -z "${DUMP_FILE}" || ! -f "${DUMP_FILE}" ]]; then
  echo "Usage: ADMIN_DATABASE_URL=postgres://.../postgres $0 <dump_file>" >&2
  exit 1
fi

if [[ -z "${ADMIN_DATABASE_URL:-}" ]]; then
  echo "Error: ADMIN_DATABASE_URL environment variable is required." >&2
  exit 1
fi

SCRATCH_DB="junto_restore_verify_$(date -u +%Y%m%d%H%M%S)"
BASE_URL="${ADMIN_DATABASE_URL%/*}"
SCRATCH_URL="${BASE_URL}/${SCRATCH_DB}"

cleanup() {
  psql "${ADMIN_DATABASE_URL}" -v ON_ERROR_STOP=1 \
    -c "DROP DATABASE IF EXISTS \"${SCRATCH_DB}\" WITH (FORCE);" >/dev/null 2>&1 || true
}
trap cleanup EXIT

echo "Creating scratch database ${SCRATCH_DB}..."
psql "${ADMIN_DATABASE_URL}" -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"${SCRATCH_DB}\";"

echo "Restoring ${DUMP_FILE} into ${SCRATCH_DB}..."
pg_restore --no-owner --no-privileges --dbname="${SCRATCH_URL}" "${DUMP_FILE}"

echo "Verifying core tables..."
RECORDS_COUNT="$(psql "${SCRATCH_URL}" -tAc "SELECT count(*) FROM creative_records;")"
AUDIT_COUNT="$(psql "${SCRATCH_URL}" -tAc "SELECT count(*) FROM audit_events;")"

echo "Restore verification passed: creative_records=${RECORDS_COUNT}, audit_events=${AUDIT_COUNT}"
