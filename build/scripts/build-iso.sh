#!/usr/bin/env bash
# Build a RigelOS ISO with Debian live-build.
#
# The script stages repository files into the live-build tree, so a clean
# checkout is enough to reproduce an image. It never edits tracked files.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${REPO_ROOT}/build/out"
WORK_DIR="${OUT_DIR}/live"
CLEAN=0
CACHE_ARGS=()

usage() {
    cat <<'USAGE'
Usage: sudo build/scripts/build-iso.sh [--clean] [--no-cache]

  --clean     remove the previous build tree and outputs first
  --no-cache  rebuild package lists from scratch
USAGE
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --clean) CLEAN=1 ;;
        --no-cache) CACHE_ARGS+=(--apt-source-archives false) ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

if [ "$(id -u)" -ne 0 ]; then
    echo "build-iso.sh must run as root: live-build needs chroot and loop mounts" >&2
    exit 1
fi

for tool in lb debootstrap mksquashfs xorriso; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "missing build dependency: $tool (see docs/iso-build.md)" >&2
        exit 1
    fi
done

if [ "$CLEAN" -eq 1 ]; then
    echo "==> removing previous build tree"
    rm -rf "$WORK_DIR"
fi

echo "==> preparing build tree at $WORK_DIR"
mkdir -p "$WORK_DIR" "$OUT_DIR"
rsync -a --delete "${REPO_ROOT}/build/live-build/" "$WORK_DIR/"

INCLUDES="${WORK_DIR}/config/includes.chroot"
mkdir -p "${INCLUDES}/etc/sysctl.d" \
         "${INCLUDES}/etc/default/grub.d" \
         "${INCLUDES}/usr/share/backgrounds/rigel" \
         "${INCLUDES}/etc/calamares"

echo "==> staging system configuration"
cp "${REPO_ROOT}"/system/configuration/sysctl/*.conf "${INCLUDES}/etc/sysctl.d/"
cp "${REPO_ROOT}"/system/configuration/grub/*.cfg "${INCLUDES}/etc/default/grub.d/"
cp "${REPO_ROOT}"/installer/*.conf "${INCLUDES}/etc/calamares/" 2>/dev/null || true
cp -r "${REPO_ROOT}/installer/branding" "${INCLUDES}/etc/calamares/"
cp "${REPO_ROOT}"/branding/wallpapers/*.png "${INCLUDES}/usr/share/backgrounds/rigel/"

if compgen -G "${REPO_ROOT}/build/packages/*.deb" > /dev/null; then
    echo "==> staging local packages"
    mkdir -p "${WORK_DIR}/config/packages.chroot"
    cp "${REPO_ROOT}"/build/packages/*.deb "${WORK_DIR}/config/packages.chroot/"
else
    echo "==> no local packages in build/packages, continuing with the Debian archive"
fi

echo "==> running live-build"
cd "$WORK_DIR"
lb build "${CACHE_ARGS[@]}"

ISO="$(find "$WORK_DIR" -maxdepth 1 -name '*.iso' -type f | head -n 1)"
if [ -z "$ISO" ]; then
    echo "live-build finished without producing an ISO" >&2
    exit 1
fi

TARGET="${OUT_DIR}/rigelos-0.1-amd64.iso"
mv "$ISO" "$TARGET"
( cd "$OUT_DIR" && sha256sum "$(basename "$TARGET")" > "$(basename "$TARGET").sha256" )

echo "==> wrote $TARGET"
cat "${TARGET}.sha256"
