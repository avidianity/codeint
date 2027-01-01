#!/usr/bin/env bash
set -euo pipefail
is_valid_semver_tag() {
  local tag="$1"
  local semver_regex='^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-((0|[1-9][0-9]*)|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)(\.((0|[1-9][0-9]*)|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*))*)?$'
  (
    export LC_ALL=C
    [[ "$tag" =~ $semver_regex ]]
  )
}
resolve_version() {
  VERSION="${INPUT_VERSION:-latest}"
  if [ -z "$VERSION" ]; then
    VERSION="latest"
  fi
  if [ "$VERSION" != "latest" ] && ! is_valid_semver_tag "$VERSION"; then
    printf 'codeint action: invalid version %s; expected latest or a SemVer tag such as v0.9.0\n' "$VERSION" >&2
    exit 1
  fi
}
resolve_install_dir() {
  if [ -n "${CODEINT_INSTALL_DIR:-}" ]; then
    INSTALL_DIR="$CODEINT_INSTALL_DIR"
  elif [ -n "${HOME:-}" ]; then
    INSTALL_DIR="$HOME/.local/bin"
  else
    printf 'codeint action: neither CODEINT_INSTALL_DIR nor HOME is set\n' >&2
    exit 1
  fi
}
resolve_installer_script() {
  if [ -n "${ACTION_PATH:-}" ]; then
    INSTALLER_SCRIPT="$ACTION_PATH/install.sh"
  else
    local script_dir
    script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    INSTALLER_SCRIPT="$(cd "$script_dir/.." && pwd)/install.sh"
  fi
  if [ ! -f "$INSTALLER_SCRIPT" ]; then
    printf 'codeint action: local installer not found at %s\n' "$INSTALLER_SCRIPT" >&2
    exit 1
  fi
}
run_installer() {
  if [ "$VERSION" = "latest" ]; then
    unset CODEINT_VERSION
    bash "$INSTALLER_SCRIPT"
  else
    CODEINT_VERSION="$VERSION" bash "$INSTALLER_SCRIPT"
  fi
}
verify_installed_version() {
  if [ "$VERSION" = "latest" ]; then
    return 0
  fi
  local expected_version installed_version
  expected_version="${VERSION#v}"
  installed_version="$("$INSTALL_DIR/codeint" --version | tr -d '\r')"
  if [ "$installed_version" != "codeint $expected_version" ]; then
    printf 'codeint action: expected installed version codeint %s for tag %s, got %s\n' \
      "$expected_version" "$VERSION" "$installed_version" >&2
    exit 1
  fi
}
resolve_version
resolve_install_dir
resolve_installer_script
run_installer
verify_installed_version
echo "$INSTALL_DIR" >> "$GITHUB_PATH"
