# ADR 0001 — Debian 13 stable as the base

- Status: accepted
- Date: 2026-12-28

## Context

RigelOS needs a base distribution with predictable releases, a large hardware
driver and firmware set, a mature package manager, and a licensing posture that
permits redistribution of firmware and vendor drivers. Candidates were Debian,
Ubuntu LTS, Arch, and a from-scratch LFS build.

## Decision

Use Debian 13 stable (trixie) as the base, x86_64 first.

## Rationale

- Debian's kernel and firmware packages cover the widest hardware range without
  patching, which matters for the plug-and-play goal.
- Stable means a fixed ABI target for the compositor and shell over the release
  cycle.
- `non-free-firmware` is a first-class archive component, so Wi-Fi and GPU
  firmware can ship on the ISO legally and reproducibly.
- APT and dpkg are well understood; building a parallel package manager is not
  on the critical path, and `.rpk` handles only native applications.

## Consequences

- Newer kernels and Mesa arrive via backports, which must be tested per release.
- Ubuntu-only packaging practices are unavailable; PPAs are not used.
- Debian's free-software policy constrains what can be in `main`; Rigel packages
  live in their own archive with their own signing.

## Revisit if

Debian stable's kernel lags reference hardware by more than one release cycle,
or firmware redistribution terms change.
