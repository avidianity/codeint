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
VERSION="${INPUT_VERSION:-latest}"
if [ -z "$VERSION" ]; then
  VERSION="latest"
fi
if [ "$VERSION" != "latest" ] && ! is_valid_semver_tag "$VERSION"; then
  printf 'codeint action: invalid version %s; expected latest or a SemVer tag such as v0.9.0\n' "$VERSION" >&2
  exit 1
fi
if [ -n "${CODEINT_INSTALL_DIR:-}" ]; then
  INSTALL_DIR="$CODEINT_INSTALL_DIR"
elif [ -n "${HOME:-}" ]; then
  INSTALL_DIR="$HOME/.local/bin"
else
  printf 'codeint action: neither CODEINT_INSTALL_DIR nor HOME is set\n' >&2
  exit 1
fi
if [ -n "${ACTION_PATH:-}" ]; then
  INSTALLER_SCRIPT="$ACTION_PATH/install.sh"
else
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  INSTALLER_SCRIPT="$(cd "$SCRIPT_DIR/.." && pwd)/install.sh"
fi
if [ ! -f "$INSTALLER_SCRIPT" ]; then
  printf 'codeint action: local installer not found at %s\n' "$INSTALLER_SCRIPT" >&2
  exit 1
fi
if [ "$VERSION" = "latest" ]; then
  unset CODEINT_VERSION
  bash "$INSTALLER_SCRIPT"
else
  CODEINT_VERSION="$VERSION" bash "$INSTALLER_SCRIPT"
fi
if [ "$VERSION" != "latest" ]; then
  EXPECTED_VERSION="${VERSION#v}"
  INSTALLED_VERSION="$("$INSTALL_DIR/codeint" --version | tr -d '\r')"
  if [ "$INSTALLED_VERSION" != "codeint $EXPECTED_VERSION" ]; then
    printf 'codeint action: expected installed version codeint %s for tag %s, got %s\n' \
      "$EXPECTED_VERSION" "$VERSION" "$INSTALLED_VERSION" >&2
    exit 1
  fi
fi
echo "$INSTALL_DIR" >> "$GITHUB_PATH"
