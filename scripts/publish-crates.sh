#!/usr/bin/env bash
set -euo pipefail

CRATES=(
  codeint-model
  codeint-plugin-sdk
  codeint-config
  codeint-git
  codeint-lang-batch
  codeint-lang-csharp
  codeint-lang-css
  codeint-lang-dart
  codeint-lang-go
  codeint-lang-php
  codeint-lang-powershell
  codeint-lang-python
  codeint-lang-rust
  codeint-lang-shell
  codeint-lang-sql
  codeint-lang-ts
  codeint-metrics
  codeint-plugin-host
  codeint-report
  codeint
)

USER_AGENT="codeint-release (https://github.com/avidianity/codeint)"
CURRENT_LOG_FILE=""

cleanup_temp_log() {
  if [ -n "$CURRENT_LOG_FILE" ]; then
    rm -f "$CURRENT_LOG_FILE"
    CURRENT_LOG_FILE=""
  fi
}

trap cleanup_temp_log EXIT INT TERM

workspace_version() {
  python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])'
}

crate_version_status() {
  local crate="$1"
  local version="$2"
  curl -sS -o /dev/null -w '%{http_code}' \
    -H "User-Agent: $USER_AGENT" \
    "https://crates.io/api/v1/crates/$crate/$version"
}

publish_crate() {
  local crate="$1"
  local version="$2"
  local wait_on_rate_limit="$3"
  local max_rate_attempts=15
  local max_index_attempts=4
  local rate_attempts=0
  local index_attempts=0
  local log_file status

  log_file="$(mktemp)"
  CURRENT_LOG_FILE="$log_file"
  while true; do
    set +e
    cargo publish --locked -p "$crate" >"$log_file" 2>&1
    status=$?
    set -e
    cat "$log_file"

    if [ "$status" -eq 0 ]; then
      cleanup_temp_log
      return 0
    fi

    if grep -qiE 'already uploaded|already exists' "$log_file"; then
      printf 'Skipping %s %s: already uploaded on crates.io\n' "$crate" "$version"
      cleanup_temp_log
      return 0
    fi

    if [ "$wait_on_rate_limit" = "true" ] \
      && grep -qiE '429|too many|rate limit' "$log_file" \
      && [ "$rate_attempts" -lt "$max_rate_attempts" ]; then
      rate_attempts=$((rate_attempts + 1))
      printf 'Rate limited publishing %s %s (attempt %d/%d); waiting 60s...\n' \
        "$crate" "$version" "$rate_attempts" "$max_rate_attempts" >&2
      sleep 60
      continue
    fi

    if grep -qiE 'no matching package named|failed to select a version for' "$log_file" \
      && [ "$index_attempts" -lt "$max_index_attempts" ]; then
      index_attempts=$((index_attempts + 1))
      printf 'Waiting for crates.io index propagation before publishing %s %s (attempt %d/%d)...\n' \
        "$crate" "$version" "$index_attempts" "$max_index_attempts" >&2
      sleep 15
      continue
    fi

    cleanup_temp_log
    printf 'Failed to publish %s %s (exit %d)\n' "$crate" "$version" "$status" >&2
    return "$status"
  done
}

publish_all_crates() {
  local version="$1"
  local wait_on_rate_limit="$2"
  local crate status

  for crate in "${CRATES[@]}"; do
    status="$(crate_version_status "$crate" "$version")"
    case "$status" in
      200)
        printf 'Skipping %s %s: already published on crates.io\n' "$crate" "$version"
        ;;
      404)
        printf 'Publishing %s %s...\n' "$crate" "$version"
        publish_crate "$crate" "$version" "$wait_on_rate_limit"
        ;;
      *)
        printf 'Unexpected HTTP %s from crates.io checking %s %s\n' "$status" "$crate" "$version" >&2
        exit 1
        ;;
    esac
  done
}

main() {
  local dry_run="false"
  local wait_on_rate_limit="false"
  local expected_version="${EXPECTED_VERSION:-}"
  local version

  while [ "$#" -gt 0 ]; do
    case "$1" in
      --dry-run) dry_run="true" ;;
      --wait-on-rate-limit) wait_on_rate_limit="true" ;;
      *)
        printf 'Usage: %s [--dry-run] [--wait-on-rate-limit]\n' "$0" >&2
        exit 1
        ;;
    esac
    shift
  done

  version="$(workspace_version)"
  if [ -z "$version" ]; then
    printf 'Failed to read [workspace.package].version from Cargo.toml\n' >&2
    exit 1
  fi
  if [ -n "$expected_version" ] && [ "$version" != "$expected_version" ]; then
    printf 'Version mismatch: Cargo.toml has %s, expected %s\n' "$version" "$expected_version" >&2
    exit 1
  fi

  if [ "$dry_run" = "true" ]; then
    cargo publish --workspace --dry-run --locked
    return 0
  fi

  publish_all_crates "$version" "$wait_on_rate_limit"
}

main "$@"
