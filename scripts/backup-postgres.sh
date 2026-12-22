#!/usr/bin/env bash
set -euo pipefail

# Creates a compressed custom-format PostgreSQL backup using pg_dump.
# Usage: DATABASE_URL=postgres://... ./scripts/backup-postgres.sh [output_dir_or_dump_file]

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "Error: DATABASE_URL environment variable is required." >&2
  exit 1
fi

TARGET="${1:-./backups}"
if [[ "${TARGET}" == *.dump ]]; then
  mkdir -p "$(dirname "${TARGET}")"
  OUT_FILE="${TARGET}"
else
  mkdir -p "${TARGET}"
  TIMESTAMP="$(date -u +%Y%m%dT%H%M%SZ)"
  OUT_FILE="${TARGET}/junto-${TIMESTAMP}.dump"
fi

echo "Backing up PostgreSQL to ${OUT_FILE}..."
pg_dump --format=custom --no-owner --no-privileges --file="${OUT_FILE}" "${DATABASE_URL}"
echo "Backup complete: ${OUT_FILE}"
