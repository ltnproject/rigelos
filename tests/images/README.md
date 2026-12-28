# Image tests

Planned automated checks against a built ISO. None are implemented; there is no
ISO to test yet.

## Intended coverage

1. **Boot smoke test** in QEMU with OVMF: the live image reaches a login prompt
   or shell within a time budget, and the journal contains no failed units.
2. **Install smoke test**: Calamares runs unattended against a virtual disk with
   a preseeded configuration, then the installed disk boots.
3. **Preservation test**: a virtual disk pre-loaded with a Windows-like ESP and
   NTFS partition is installed alongside; the original partitions must be
   byte-identical afterwards.
4. **Package signature test**: every `.rpk` staged into the image verifies, and
   an unsigned package is rejected by the store.
5. **Reproducibility check**: two builds from the same commit produce identical
   SHA-256 sums, once `SOURCE_DATE_EPOCH` handling is complete.

## Why not yet

The ISO pipeline itself is unverified, so a failing image test would not tell us
whether the test or the image is wrong. These land after the first successful
manual build.
