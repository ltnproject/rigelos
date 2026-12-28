# Build system

Two pipelines live here: the one that produces a bootable live image, and the
scripts that move that image onto media.

| Path | Purpose |
| --- | --- |
| `live-build/auto/config` | live-build configuration for Debian 13, amd64, hybrid ISO |
| `live-build/config/package-lists/` | Target package sets, split by role |
| `live-build/config/hooks/` | Chroot hooks: identity, service enablement, cleanup |
| `scripts/build-iso.sh` | Stages repository files, runs live-build, writes checksums |
| `scripts/make-usb.sh` | Verified write to a USB device |
| `packages/` | Local `.deb` files staged into the image (empty until Rigel packages exist) |

## Status

Configuration only. No ISO has been built from this tree. The package lists name
target packages that have not been resolved against a Debian 13 archive, so the
first `lb build` should be expected to fail on missing or renamed packages; that
is the intended feedback loop, not a hidden problem.

## Ordering rule

Anything that must exist before the image boots belongs in
`config/includes.chroot` or a hook that runs early and fails loudly. Cosmetic
work goes late. A hook that swallows errors hides a broken image, so the hooks
here use `set -e` and only tolerate failure where the failure is genuinely
optional.
