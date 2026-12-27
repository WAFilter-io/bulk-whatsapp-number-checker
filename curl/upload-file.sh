#!/usr/bin/env bash
# Upload a CSV, Excel or text file (up to 1,000 numbers or 20 MB), wait, and download the results.
# Usage: WAFILTER_KEY=sk_live_... ./upload-file.sh leads.xlsx > results.csv
set -euo pipefail

API="${WAFILTER_URL:-https://wafilter.io/api/v1}"
field() { sed -nE "s/.*\"$1\":\"([^\"]*)\".*/\1/p"; }

ANSWER=$(curl -sS -X POST "$API/bulk-tasks" -H "X-API-Key: $WAFILTER_KEY" \
  -F "service_type=ws_valid_batch" -F "file=@$1")
echo "$ANSWER" >&2
TASK=$(echo "$ANSWER" | field task_id)
[ -n "$TASK" ] || exit 1

while :; do
  STATUS=$(curl -sS "$API/bulk-tasks/$TASK" -H "X-API-Key: $WAFILTER_KEY" | field status)
  echo "$TASK: $STATUS" >&2
  case "$STATUS" in done) break ;; failed | stopped) exit 1 ;; esac
  sleep "${EVERY:-30}"
done
curl -sS "$API/bulk-tasks/$TASK/results.csv" -H "X-API-Key: $WAFILTER_KEY"
