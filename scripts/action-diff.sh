#!/usr/bin/env bash
set -euo pipefail
BASE="$INPUT_BASE_REF"
if [ -z "$BASE" ]; then
  if [ -n "$GITHUB_BASE_REF" ]; then
    BASE="origin/$GITHUB_BASE_REF"
  else
    BASE="HEAD~1"
  fi
fi
WORKSPACE="$PWD"
MD_FILE="codeint-report.md"
SARIF_FILE="codeint.sarif"
JSON_FILE="codeint-diff.json"
run_sarif_pass() {
  set +e
  "$@"
  local sarif_code=$?
  set -e
  echo "sarif-exit-code=$sarif_code" >> "$GITHUB_OUTPUT"
  if [ "$sarif_code" = "0" ] || [ "$sarif_code" = "1" ]; then
    echo "sarif-file=$SARIF_FILE" >> "$GITHUB_OUTPUT"
  else
    rm -f "$WORKSPACE/$SARIF_FILE"
    printf 'codeint action: SARIF pass exited with unexpected code %s\n' "$sarif_code" >&2
  fi
}
cd "$INPUT_PATH"
echo "base-ref=$BASE" >> "$GITHUB_OUTPUT"
if [ "${INPUT_CHECK_RUN:-false}" = "true" ]; then
  set +e
  codeint diff "$BASE" --all --format json --output "$WORKSPACE/$JSON_FILE"
  EXIT_CODE=$?
  set -e
  echo "exit-code=$EXIT_CODE" >> "$GITHUB_OUTPUT"
  if [ "$EXIT_CODE" = "0" ] || [ "$EXIT_CODE" = "1" ]; then
    echo "json-file=$JSON_FILE" >> "$GITHUB_OUTPUT"
    codeint report "$WORKSPACE/$JSON_FILE" --format markdown --output "$WORKSPACE/$MD_FILE"
    echo "markdown-file=$MD_FILE" >> "$GITHUB_OUTPUT"
    if [ "${INPUT_UPLOAD_SARIF:-false}" = "true" ]; then
      run_sarif_pass codeint report "$WORKSPACE/$JSON_FILE" --format sarif --output "$WORKSPACE/$SARIF_FILE"
    fi
  else
    rm -f "$WORKSPACE/$JSON_FILE"
  fi
  exit 0
fi
set +e
codeint diff "$BASE" --format markdown --output "$WORKSPACE/$MD_FILE"
EXIT_CODE=$?
set -e
echo "exit-code=$EXIT_CODE" >> "$GITHUB_OUTPUT"
echo "markdown-file=$MD_FILE" >> "$GITHUB_OUTPUT"
if [ "${INPUT_UPLOAD_SARIF:-false}" = "true" ] && { [ "$EXIT_CODE" = "0" ] || [ "$EXIT_CODE" = "1" ]; }; then
  run_sarif_pass codeint diff "$BASE" --format sarif --output "$WORKSPACE/$SARIF_FILE"
fi
