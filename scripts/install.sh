#!/usr/bin/env bash
# Install or update `feature-map` from public GitHub Releases (coreyepstein/feature-map).
# Requires `curl`, `tar`, and `shasum` or `sha256sum`.
#
# Usage:
#   curl -fsSL https://github.com/coreyepstein/feature-map/releases/latest/download/install.sh | bash
#
# Optional overrides:
#   FEATURE_MAP_VERSION=v0.1.0     Install a specific release tag (default: latest)
#   FEATURE_MAP_INSTALL_DIR=DIR    Destination directory (default: $HOME/.local/bin)
#   FEATURE_MAP_REPO=OWNER/REPO    Source repo (default: coreyepstein/feature-map)
set -euo pipefail

REPO="${FEATURE_MAP_REPO:-coreyepstein/feature-map}"
INSTALL_DIR="${FEATURE_MAP_INSTALL_DIR:-${HOME}/.local/bin}"
VERSION="${FEATURE_MAP_VERSION:-}"

if ! command -v curl >/dev/null 2>&1; then
  echo "error: curl is required to download feature-map." >&2
  exit 1
fi

OS_RAW="$(uname -s)"
ARCH_RAW="$(uname -m)"

case "${OS_RAW}" in
  Darwin) OS="darwin" ;;
  Linux) OS="linux" ;;
  *)
    echo "error: unsupported OS '${OS_RAW}'. On Windows run scripts/install.ps1." >&2
    exit 1
    ;;
esac

case "${ARCH_RAW}" in
  arm64|aarch64) ARCH="arm64" ;;
  x86_64|amd64) ARCH="x64" ;;
  *)
    echo "error: unsupported CPU architecture '${ARCH_RAW}'." >&2
    exit 1
    ;;
esac

ASSET="feature-map-${OS}-${ARCH}.tar.gz"
if [ -n "${VERSION}" ]; then
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
else
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/feature-map-install.XXXXXX")"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "Downloading ${ASSET} from ${REPO}..."
curl -fsSL "${BASE_URL}/${ASSET}" -o "${TMP_DIR}/${ASSET}"
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"

EXPECTED="$(awk -v f="${ASSET}" '$2 == f { print $1 }' "${TMP_DIR}/SHA256SUMS.txt")"
if [ -z "${EXPECTED}" ]; then
  echo "error: ${ASSET} not found in SHA256SUMS.txt" >&2
  exit 1
fi

if command -v shasum >/dev/null 2>&1; then
  ACTUAL="$(shasum -a 256 "${TMP_DIR}/${ASSET}" | awk '{ print $1 }')"
elif command -v sha256sum >/dev/null 2>&1; then
  ACTUAL="$(sha256sum "${TMP_DIR}/${ASSET}" | awk '{ print $1 }')"
else
  echo "error: neither shasum nor sha256sum is available for checksum verification" >&2
  exit 1
fi

if [ "${EXPECTED}" != "${ACTUAL}" ]; then
  echo "error: SHA-256 mismatch for ${ASSET} (expected ${EXPECTED}, got ${ACTUAL})" >&2
  exit 1
fi

tar -C "${TMP_DIR}" -xzf "${TMP_DIR}/${ASSET}"
if [ ! -f "${TMP_DIR}/feature-map" ]; then
  echo "error: extracted archive did not contain feature-map binary" >&2
  exit 1
fi

mkdir -p "${INSTALL_DIR}"
STAGE="${INSTALL_DIR}/.feature-map.tmp.$$"
cp "${TMP_DIR}/feature-map" "${STAGE}"
chmod 0755 "${STAGE}"
if [ "${OS}" = "darwin" ] && command -v xattr >/dev/null 2>&1; then
  xattr -d com.apple.quarantine "${STAGE}" 2>/dev/null || true
fi
mv -f "${STAGE}" "${INSTALL_DIR}/feature-map"

INSTALLED_VER="$("${INSTALL_DIR}/feature-map" --version)"
echo "Installed ${INSTALLED_VER} -> ${INSTALL_DIR}/feature-map (SHA-256 verified)"

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    echo ""
    echo "Add ${INSTALL_DIR} to your PATH to call 'feature-map' directly:"
    echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac
