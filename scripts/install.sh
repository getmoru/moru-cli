#!/usr/bin/env sh
set -eu

REPO="${MORU_CLI_REPO:-taehwandev/moru-cli}"
INSTALL_DIR="${MORU_INSTALL_DIR:-$HOME/.moru/bin}"
FROM_SOURCE=0

for arg in "$@"; do
  case "$arg" in
    --from-source)
      FROM_SOURCE=1
      ;;
    -h|--help)
      echo "Usage: $0 [--from-source]"
      echo "  --from-source  Build locally with cargo build --release and install to \$INSTALL_DIR (default: ~/.moru/bin)"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

print_path_hint() {
  echo "Installed moru to ${INSTALL_DIR}/moru"
  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      echo "Add to PATH: export PATH=\"${INSTALL_DIR}:\$PATH\""
      ;;
  esac
}

if [ "$FROM_SOURCE" -eq 1 ]; then
  if [ -f "Cargo.toml" ]; then
    SRC_ROOT="$(pwd)"
  else
    SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
    SRC_ROOT="$(CDPATH= cd -- "${SCRIPT_DIR}/.." && pwd)"
  fi
  echo "Building moru from source in ${SRC_ROOT}..."
  (cd "$SRC_ROOT" && cargo build --release)
  mkdir -p "$INSTALL_DIR"
  install -m 0755 "${SRC_ROOT}/target/release/moru" "${INSTALL_DIR}/moru"
  print_path_hint
  exit 0
fi

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin) OS_TAG="apple-darwin" ;;
  Linux)  OS_TAG="unknown-linux-gnu" ;;
  *)
    echo "Unsupported OS: $OS" >&2
    exit 1
    ;;
esac

case "$ARCH" in
  arm64|aarch64) ARCH_TAG="aarch64" ;;
  x86_64|amd64)  ARCH_TAG="x86_64" ;;
  *)
    echo "Unsupported architecture: $ARCH" >&2
    exit 1
    ;;
esac

TARGET="${ARCH_TAG}-${OS_TAG}"
VERSION="${MORU_VERSION:-latest}"

if [ "$VERSION" = "latest" ]; then
  URL="https://github.com/${REPO}/releases/latest/download/moru-${TARGET}.tar.gz"
else
  URL="https://github.com/${REPO}/releases/download/${VERSION}/moru-${TARGET}.tar.gz"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading moru (${TARGET}) from ${URL}..."
curl -fsSL "$URL" -o "${TMP_DIR}/moru.tar.gz"
tar -xzf "${TMP_DIR}/moru.tar.gz" -C "$TMP_DIR"

mkdir -p "$INSTALL_DIR"
install -m 0755 "${TMP_DIR}/moru" "${INSTALL_DIR}/moru"
print_path_hint
