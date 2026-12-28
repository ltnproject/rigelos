# Hardware support policy

RigelOS targets "Windows-like plug and play" without inheriting Windows' driver
model. This document defines what that means in practice.

## Principles

1. **The Linux kernel is the driver boundary.** Hardware is supported because a
   Linux driver exists — in-tree, or as an out-of-tree module, or through a
   vendor's Linux driver. A device is "supported" only when a Linux driver binds
   to it and the device passes its functional test.
2. **Firmware is data, not code.** Firmware blobs are distributed from
   `linux-firmware` and vendor firmware packages, versioned and checksummed.
   Firmware is never treated as a driver and never loaded on behalf of a
   userspace component.
3. **No silent kernel-module loading.** Nothing in RigelOS auto-loads a kernel
   module that did not ship with the distribution and is not signed by a key the
   kernel trusts. Optional modules are installed by explicit user action with a
   clear statement of what will be loaded and from where.
4. **Fail visibly.** Unknown devices produce a report with hardware IDs, the
   bus, the matched database entries (if any) and a suggested next step. Silent
   failure is a bug.
5. **Rollback is mandatory.** Every driver installation is a transaction with a
   recorded inverse. A driver that breaks boot must be removable from the
   previous session, including from a recovery target.

## Support tiers

| Tier | Meaning | Who can install |
| --- | --- | --- |
| Core | In-kernel driver, present on every install | Default |
| Extended | Out-of-tree or optional firmware, shipped in the ISO pool | User opt-in, recommended by hardware detection |
| Vendor | Vendor-supplied Linux driver, redistributed under its licence | User opt-in with licence shown |
| Experimental | Works on tested hardware, known gaps documented | User opt-in, warning shown |
| Unsupported | No Linux driver, or driver breaks the system | Never offered as installable |

A tier is assigned per device ID, not per vendor or per class. A Wi-Fi chipset
family may be Core while one revision of it is Experimental.

## What "tested" means

A device is listed with a tier only when:

- the driver binds and the device enumerates in `lspci`/`lsusb`/`/sys`,
- the functional test in `tests/hardware/` passes (network association,
  audio playback, suspend/resume, hot-plug),
- the result is recorded with kernel version, firmware version and machine.

The compatibility matrix in `hardware/compatibility/` is generated from those
records, not hand-written.

## Non-goals

- Loading Windows `.sys` drivers in the Linux kernel. This is not technically
  possible in general and will not be attempted.
- Bundling proprietary drivers without redistribution rights.
- Claiming support for hardware nobody has tested.
