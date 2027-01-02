#!/usr/bin/env bash
set -euo pipefail

fail_usage() {
  printf 'corpus-eval-changes.sh: %s\n' "$1" >&2
  exit 2
}

require_value() {
  if [ "$1" -lt 2 ]; then
    fail_usage "$2 requires a value"
  fi
}

is_markdown_path() {
  case "$1" in
    *.md) return 0 ;;
    *) return 1 ;;
  esac
}

is_test_only_path() {
  case "$1" in
    plugins/*/src/* | crates/*/src/*) return 1 ;;
    plugins/*/tests/* | crates/*/tests/*) return 0 ;;
    *) return 1 ;;
  esac
}

is_plugin_or_crate_path() {
  case "$1" in
    plugins/* | wit/* | crates/cli/* | crates/config/* | crates/git/* | crates/metrics/* | crates/model/* | crates/plugin-host/* | crates/report/*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

is_eval_or_build_path() {
  case "$1" in
    eval/Cargo.toml | eval/build.rs | eval/corpus.json | eval/src/* | eval/oracles/* | Cargo.toml | Cargo.lock | rust-toolchain | rust-toolchain.toml | .cargo/*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

is_workflow_path() {
  case "$1" in
    .github/workflows/corpus-eval.yml | .github/actions/setup-eval-runtime/* | .github/actions/rust-cache/* | scripts/retry-download.sh | scripts/corpus-eval-changes.sh)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

is_relevant_path() {
  if is_markdown_path "$1" || is_test_only_path "$1"; then
    return 1
  fi
  is_plugin_or_crate_path "$1" || is_eval_or_build_path "$1" || is_workflow_path "$1"
}

emit_result() {
  local run_eval="$1"
  local github_output="$2"
  local count="$3"
  local matched="$4"
  if [ -n "$github_output" ]; then
    printf 'run_eval=%s\n' "$run_eval" >> "$github_output"
  fi
  if [ -z "$github_output" ]; then
    printf 'run_eval=%s\n' "$run_eval"
  fi
  if [ -n "$matched" ]; then
    printf 'Classified %s changed file(s): run_eval=%s (matched: %s)\n' "$count" "$run_eval" "$matched" >&2
    return 0
  fi
  printf 'Classified %s changed file(s): run_eval=%s\n' "$count" "$run_eval" >&2
}

DIFF_FILE=""

cleanup() {
  if [ -n "$DIFF_FILE" ]; then
    rm -f "$DIFF_FILE"
  fi
}

trap cleanup EXIT

classify_diff() {
  local base="$1"
  local github_output="$2"
  DIFF_FILE="$(mktemp)"

  if ! git diff --name-only --no-renames -z "${base}...HEAD" > "$DIFF_FILE"; then
    printf 'corpus-eval-changes.sh: failed to diff %s...HEAD\n' "$base" >&2
    exit 1
  fi

  local count=0
  local run_eval="false"
  local matched=""
  local path=""
  while IFS= read -r -d '' path; do
    count=$((count + 1))
    if [ -z "$matched" ] && is_relevant_path "$path"; then
      run_eval="true"
      matched="$path"
    fi
  done < "$DIFF_FILE"

  emit_result "$run_eval" "$github_output" "$count" "$matched"
}

main() {
  local base=""
  local github_output=""

  while [ "$#" -gt 0 ]; do
    case "$1" in
      --base)
        require_value "$#" "--base"
        base="$2"
        shift 2
        ;;
      --github-output)
        require_value "$#" "--github-output"
        github_output="$2"
        shift 2
        ;;
      *)
        fail_usage "unknown argument $1"
        ;;
    esac
  done

  if [ -z "$base" ]; then
    fail_usage "usage: corpus-eval-changes.sh --base <git-ref> [--github-output <file>]"
  fi

  classify_diff "$base" "$github_output"
}

main "$@"
