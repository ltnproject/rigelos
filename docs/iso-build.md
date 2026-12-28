# Building the RigelOS ISO

## Host requirements

Debian 13 (trixie) or the `build/` container. `live-build` must match the
target release; building trixie images with a bookworm `live-build` produces a
broken initrd.

```sh
sudo apt install live-build debootstrap squashfs-tools xorriso \
                 isolinux syslinux-efi grub-efi-amd64-bin mtools \
                 dosfstools zstd
```

## Pipeline

```sh
sudo build/scripts/build-iso.sh            # full build
sudo build/scripts/build-iso.sh --clean    # discard previous tree
sudo build/scripts/build-iso.sh --no-cache # rebuild package lists from scratch
```

The script:

1. Copies `build/live-build/` into a scratch tree under `build/out/live/`.
2. Runs `lb config` with the arguments in `build/live-build/auto/config`
   (Debian 13, amd64, hybrid ISO, zstd squashfs, non-free-firmware enabled).
3. Stages Rigel packages from `build/packages/` into
   `config/packages.chroot/` and local APT lists into `config/archives/`.
4. Runs chroot hooks from `build/live-build/config/hooks/` — branding, service
   enablement, driver store population, Calamares installation.
5. Builds the ISO with `lb build` and writes checksums to
   `build/out/rigelos-<version>-amd64.iso.sha256`.

## Package sources

| Source | Purpose |
| --- | --- |
| Debian 13 main, contrib, non-free-firmware | Base system, kernel, firmware |
| Rigel local packages (`build/packages/*.deb`) | Rigel components not yet in an archive |
| Rigel archive (future) | Signed Rigel packages, driver store |

`--offline` builds skip the Rigel archive and produce an ISO with only Essential
Drivers; the installer then offers downloaded packages at install time.

## Determinism

The release build sets `SOURCE_DATE_EPOCH` from the commit timestamp and runs
`lb build` with `--debootstrap-options "--variant=minbase"`. Reproducibility is
verified in Phase 8 by comparing two builds' SHA-256 sums; until then, treat ISO
hashes as build-specific.

## Writing media

```sh
build/scripts/make-usb.sh build/out/rigelos-0.1-amd64.iso /dev/sdX
```

The script refuses to write to a mounted device, verifies the ISO checksum,
writes with `dd` and `conv=fsync`, and re-reads the first and last megabyte to
confirm. It is intentionally not a GUI; the Windows and Linux USB creator
applications wrap the same steps.

## Known gaps

- Calamares configuration exists in `installer/` but has never run. The module
  sequence, partitioning policy and branding are unverified against Calamares
  3.3, and the driver-selection module is deliberately left out of the sequence
  because its packages do not exist yet.
- No Rigel kernel package exists yet; the ISO uses the Debian kernel with a
  config fragment applied only when `system/kernel/` produces a package.
- Secure Boot signing is not implemented. The ISO boots with Secure Boot
  disabled or in setup mode.
