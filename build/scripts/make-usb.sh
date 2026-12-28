#!/usr/bin/env bash
# Write a RigelOS ISO to a USB device, verifying before and after.
#
# This is deliberately conservative: writing to the wrong block device
# destroys data, so every check fails closed.
set -euo pipefail

usage() {
    cat <<'USAGE'
Usage: sudo build/scripts/make-usb.sh <image.iso> <device> [--yes] [--force]

  --yes    skip the interactive confirmation
  --force  allow a device that does not report itself as removable
USAGE
}

[ "$#" -ge 2 ] || { usage >&2; exit 2; }
ISO="$1"; DEVICE="$2"; shift 2
ASSUME_YES=0
FORCE=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        --yes) ASSUME_YES=1 ;;
        --force) FORCE=1 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

if [ "$(id -u)" -ne 0 ]; then
    echo "make-usb.sh must run as root to write a block device" >&2
    exit 1
fi

[ -f "$ISO" ] || { echo "image not found: $ISO" >&2; exit 1; }
[ -b "$DEVICE" ] || { echo "not a block device: $DEVICE" >&2; exit 1; }

if [ -f "${ISO}.sha256" ]; then
    echo "==> verifying image checksum"
    ( cd "$(dirname "$ISO")" && sha256sum --check --status "$(basename "${ISO}.sha256")" ) \
        || { echo "image checksum does not match ${ISO}.sha256" >&2; exit 1; }
else
    echo "warning: no ${ISO}.sha256 next to the image; skipping checksum verification" >&2
fi

DEV_NAME="$(basename "$DEVICE")"
REMOVABLE_FILE="/sys/block/${DEV_NAME}/removable"
if [ -r "$REMOVABLE_FILE" ] && [ "$(cat "$REMOVABLE_FILE")" != "1" ] && [ "$FORCE" -ne 1 ]; then
    echo "$DEVICE does not report itself as removable; refusing without --force" >&2
    exit 1
fi

MOUNTS="$(lsblk -nlo MOUNTPOINT "$DEVICE" | sed '/^$/d' || true)"
if [ -n "$MOUNTS" ]; then
    echo "$DEVICE has mounted partitions; unmount them first:" >&2
    echo "$MOUNTS" >&2
    exit 1
fi

ROOT_SOURCE="$(findmnt -no SOURCE / || true)"
if [ -n "$ROOT_SOURCE" ] && [ "$(basename "$ROOT_SOURCE")" = "$DEV_NAME" ]; then
    echo "$DEVICE holds the running root filesystem" >&2
    exit 1
fi

echo "About to overwrite $DEVICE with $ISO"
lsblk -o NAME,SIZE,MODEL,TRAN "$DEVICE" || true
if [ "$ASSUME_YES" -ne 1 ]; then
    printf 'Type the device path to continue: '
    read -r CONFIRM
    [ "$CONFIRM" = "$DEVICE" ] || { echo "aborted" >&2; exit 1; }
fi

echo "==> writing image"
dd if="$ISO" of="$DEVICE" bs=4M conv=fsync status=progress
sync

echo "==> verifying written bytes"
SIZE="$(stat -c %s "$ISO")"
if cmp -n "$SIZE" "$ISO" "$DEVICE"; then
    echo "==> write verified: first ${SIZE} bytes match the image"
else
    echo "verification failed: device contents differ from the image" >&2
    exit 1
fi
