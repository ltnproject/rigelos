# RigelOS installer

Calamares configuration for installing RigelOS to disk.

## Status

Configuration only. No ISO has been built with this configuration, and the
module versions it targets (Calamares 3.3 on Debian 13) have not been verified
against a running installer. Treat every file here as a draft until the Phase 5
installer test matrix runs.

| File | Purpose |
| --- | --- |
| `settings.conf` | Module sequence and branding selection |
| `partition.conf` | Filesystem defaults, swap choices, partitioning policy |
| `packagechooser-drivers.conf` | Driver-selection screen, disabled until packages exist |
| `branding/branding.desc` | Product name, version and colours |

`build/scripts/build-iso.sh` copies these into `/etc/calamares/` in the image.

## Partitioning policy

The first-release requirement is that a Windows installation is preserved unless
the user explicitly chooses to replace it. Three behaviours follow:

1. No destructive action is preselected (`initialPartitioningChoice: none`).
2. The summary page lists every partition that will be modified.
3. The alongside path depends on Calamares' own free-space and shrink logic,
   which has not been tested against a real Windows 11 layout. Until it is, the
   release checklist treats "preserves Windows" as unverified.

BitLocker-encrypted Windows volumes cannot be shrunk by the installer without
the recovery key; the welcome page must say so before partitioning begins.

## Driver selection

The driver screen is deliberately not in the installation sequence. It offers
six profiles, only some of which map to packages that exist in a Debian archive;
the `windows` profile is empty because Windows drivers cannot run on Linux.
Enabling the module before the Rigel driver store ships signed packages would
present installs that fail, so it stays out of `settings.conf` and carries this
warning in the configuration itself.
