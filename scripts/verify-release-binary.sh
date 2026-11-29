#!/usr/bin/env bash
set -euo pipefail

require_env() {
  local name="$1"
  local value="$2"
  if [ -z "$value" ]; then
    printf 'Missing %s environment variable\n' "$name" >&2
    exit 1
  fi
}

expected_macos_arch() {
  case "$1" in
    aarch64-apple-darwin) printf 'arm64\n' ;;
    x86_64-apple-darwin) printf 'x86_64\n' ;;
    *)
      printf 'Unsupported macOS target: %s\n' "$1" >&2
      exit 1
      ;;
  esac
}

verify_macos() {
  local target="$1"
  local binary="$2"
  local expected_arch file_info actual_archs
  expected_arch="$(expected_macos_arch "$target")"
  file_info="$(file -b "$binary")"
  actual_archs="$(lipo -archs "$binary")"
  printf 'Binary info (%s): %s\n' "$target" "$file_info"
  printf 'Mach-O archs (%s): %s (expected: %s)\n' "$target" "$actual_archs" "$expected_arch"
  if [ "$actual_archs" != "$expected_arch" ]; then
    printf "Architecture mismatch for %s: got '%s', expected '%s'\n" "$target" "$actual_archs" "$expected_arch" >&2
    exit 1
  fi
  if [ "$expected_arch" = "x86_64" ]; then
    printf 'Smoke testing %s under Rosetta 2: arch -x86_64 %s --version\n' "$target" "$binary"
    actual_version="$(arch -x86_64 "$binary" --version)"
  else
    printf 'Smoke testing %s natively: %s --version\n' "$target" "$binary"
    actual_version="$("$binary" --version)"
  fi
}

verify_linux() {
  local target="$1"
  local binary="$2"
  local is_musl="$3"
  local file_info
  if [ "$is_musl" = "true" ]; then
    file_info="$(file -b "$binary")"
    printf 'Binary info (%s): %s\n' "$target" "$file_info"
    if ! printf '%s\n' "$file_info" | grep -qE 'statically linked|static-pie linked'; then
      printf 'Expected statically linked binary for %s, got: %s\n' "$target" "$file_info" >&2
      exit 1
    fi
  fi
  actual_version="$("$binary" --version)"
}

verify_windows() {
  local binary="$1"
  actual_version="$("$binary" --version)"
  actual_version="${actual_version%$'\r'}"
}

main() {
  local target="${TARGET:-}"
  local runner_os="${RUNNER_OS:-}"
  local is_musl="${IS_MUSL:-false}"
  local expected_version_number="${EXPECTED_VERSION:-}"
  local binary expected_version

  require_env TARGET "$target"
  require_env RUNNER_OS "$runner_os"
  require_env EXPECTED_VERSION "$expected_version_number"

  if [ "$runner_os" = "Windows" ]; then
    binary="target/$target/release/codeint.exe"
  else
    binary="target/$target/release/codeint"
  fi

  if [ ! -f "$binary" ]; then
    printf 'Binary not found: %s\n' "$binary" >&2
    exit 1
  fi

  actual_version=""
  case "$runner_os" in
    macOS) verify_macos "$target" "$binary" ;;
    Linux) verify_linux "$target" "$binary" "$is_musl" ;;
    Windows) verify_windows "$binary" ;;
    *)
      printf 'Unsupported runner OS: %s\n' "$runner_os" >&2
      exit 1
      ;;
  esac

  expected_version="codeint $expected_version_number"
  printf 'Reported version (%s): %s (expected: %s)\n' "$target" "$actual_version" "$expected_version"
  if [ "$actual_version" != "$expected_version" ]; then
    printf "Version mismatch for %s: got '%s', expected '%s'\n" "$target" "$actual_version" "$expected_version" >&2
    exit 1
  fi
}

main "$@"
