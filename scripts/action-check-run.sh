#!/usr/bin/env bash
set -euo pipefail
skip_fork_pull_request() {
  if [ "${GITHUB_EVENT_NAME:-}" = "pull_request" ] && [ "${HEAD_REPO:-}" != "${GITHUB_REPOSITORY:-}" ]; then
    printf 'codeint action: skipping check run on pull request from fork (%s); fork tokens do not have checks: write permission.\n' "${HEAD_REPO:-deleted fork}"
    exit 0
  fi
}
resolve_conclusion_mode() {
  case "${INPUT_CHECK_RUN_CONCLUSION:-neutral}" in
    neutral)
      if [ "${FAIL_ON_REGRESSION:-true}" = "false" ]; then
        printf 'neutral'
      else
        printf 'auto'
      fi
      ;;
    failure)
      if [ "${FAIL_ON_REGRESSION:-true}" = "false" ] && [ "${DIFF_EXIT_CODE:-0}" = "1" ]; then
        printf 'neutral'
      else
        printf 'failure'
      fi
      ;;
    *)
      printf 'codeint action: invalid check-run-conclusion %s (expected neutral or failure)\n' "${INPUT_CHECK_RUN_CONCLUSION:-}" >&2
      exit 2
      ;;
  esac
}
publish_check_run() {
  local conclusion_mode="$1"
  local workspace="$PWD"
  cd "${INPUT_PATH:-.}"
  local args=(
    report "$workspace/$JSON_FILE"
    --publish-check-run
    --check-run-name "${INPUT_CHECK_RUN_NAME:-codeint}"
    --check-run-conclusion "$conclusion_mode"
  )
  if [ -n "${BASE_REF:-}" ]; then
    args+=(--check-run-base "$BASE_REF")
  fi
  if [ -n "${HEAD_SHA:-}" ]; then
    args+=(--check-run-head-sha "$HEAD_SHA")
  fi
  local output
  output="$(codeint "${args[@]}")"
  printf '%s\n' "$output"
  local url="${output##*: }"
  if [ -n "${GITHUB_OUTPUT:-}" ] && [[ "$url" == http://* || "$url" == https://* ]]; then
    printf 'url=%s\n' "$url" >> "$GITHUB_OUTPUT"
  fi
}
skip_fork_pull_request
CONCLUSION_MODE="$(resolve_conclusion_mode)"
publish_check_run "$CONCLUSION_MODE"
