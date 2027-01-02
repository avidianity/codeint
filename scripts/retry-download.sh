#!/usr/bin/env bash
set -euo pipefail

fail_usage() {
  printf 'retry-download.sh: %s\n' "$1" >&2
  exit 2
}

require_value() {
  if [ "$1" -lt 2 ]; then
    fail_usage "$2 requires a value"
  fi
}

validate_settings() {
  local attempts="$1"
  local wait_seconds="$2"
  if ! [[ "$attempts" =~ ^[1-9][0-9]*$ ]]; then
    fail_usage "--attempts must be a positive integer, got $attempts"
  fi
  if ! [[ "$wait_seconds" =~ ^[0-9]+([.][0-9]+)?$ ]]; then
    fail_usage "--wait-seconds must be a non-negative number, got $wait_seconds"
  fi
}

retry_delay() {
  awk -v base="$1" -v attempt="$2" 'BEGIN { printf "%g", base * attempt }'
}

report_exhaustion() {
  local description="$1"
  local attempts="$2"
  local status="$3"
  local unit="attempts"
  if [ "$attempts" -eq 1 ]; then
    unit="attempt"
  fi
  printf 'Failed to download %s after %s %s (last exit status: %s).\n' \
    "$description" "$attempts" "$unit" "$status" >&2
}

run_with_retries() {
  local attempts="$1"
  local wait_seconds="$2"
  local description="$3"
  shift 3

  local attempt status delay
  for ((attempt = 1; attempt <= attempts; attempt++)); do
    status=0
    "$@" || status=$?
    if [ "$status" -eq 0 ]; then
      return 0
    fi
    if [ "$attempt" -lt "$attempts" ]; then
      delay="$(retry_delay "$wait_seconds" "$attempt")"
      printf 'Attempt %s/%s failed while downloading %s (exit %s); retrying in %ss...\n' \
        "$attempt" "$attempts" "$description" "$status" "$delay" >&2
      sleep "$delay"
    else
      report_exhaustion "$description" "$attempts" "$status"
      return "$status"
    fi
  done
}

main() {
  local attempts=3
  local wait_seconds=5

  while [ "$#" -gt 0 ]; do
    case "$1" in
      --attempts)
        require_value "$#" "--attempts"
        attempts="$2"
        shift 2
        ;;
      --wait-seconds)
        require_value "$#" "--wait-seconds"
        wait_seconds="$2"
        shift 2
        ;;
      --)
        break
        ;;
      -*)
        fail_usage "unknown option $1"
        ;;
      *)
        break
        ;;
    esac
  done

  validate_settings "$attempts" "$wait_seconds"
  if [ "$#" -lt 3 ] || [ -z "$1" ] || [ "$2" != "--" ]; then
    fail_usage "usage: retry-download.sh [--attempts N] [--wait-seconds S] <description> -- <command> [args...]"
  fi

  local description="$1"
  shift 2
  run_with_retries "$attempts" "$wait_seconds" "$description" "$@"
}

main "$@"
