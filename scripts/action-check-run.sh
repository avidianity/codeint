#!/usr/bin/env bash
set -euo pipefail
if [ "${GITHUB_EVENT_NAME:-}" = "pull_request" ] && [ "${HEAD_REPO:-}" != "${GITHUB_REPOSITORY:-}" ]; then
  printf 'codeint action: skipping check run on pull request from fork (%s); fork tokens do not have checks: write permission.\n' "${HEAD_REPO:-deleted fork}"
  exit 0
fi
CONCLUSION_INPUT="${INPUT_CHECK_RUN_CONCLUSION:-neutral}"
case "$CONCLUSION_INPUT" in
  neutral)
    if [ "${FAIL_ON_REGRESSION:-true}" = "false" ]; then
      CONCLUSION_MODE="neutral"
    else
      CONCLUSION_MODE="auto"
    fi
    ;;
  failure)
    if [ "${FAIL_ON_REGRESSION:-true}" = "false" ] && [ "${DIFF_EXIT_CODE:-0}" = "1" ]; then
      CONCLUSION_MODE="neutral"
    else
      CONCLUSION_MODE="failure"
    fi
    ;;
  *)
    printf 'codeint action: invalid check-run-conclusion %s (expected neutral or failure)\n' "$CONCLUSION_INPUT" >&2
    exit 2
    ;;
esac
CHECK_NAME="${INPUT_CHECK_RUN_NAME:-codeint}"
WORKSPACE="$PWD"
cd "${INPUT_PATH:-.}"
ARGS=(
  report "$WORKSPACE/$JSON_FILE"
  --publish-check-run
  --check-run-name "$CHECK_NAME"
  --check-run-conclusion "$CONCLUSION_MODE"
)
if [ -n "${BASE_REF:-}" ]; then
  ARGS+=(--check-run-base "$BASE_REF")
fi
if [ -n "${HEAD_SHA:-}" ]; then
  ARGS+=(--check-run-head-sha "$HEAD_SHA")
fi
OUTPUT="$(codeint "${ARGS[@]}")"
printf '%s\n' "$OUTPUT"
URL="${OUTPUT##*: }"
if [ -n "${GITHUB_OUTPUT:-}" ] && [[ "$URL" == http://* || "$URL" == https://* ]]; then
  printf 'url=%s\n' "$URL" >> "$GITHUB_OUTPUT"
fi
