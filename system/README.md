# System configuration

Configuration that shapes the installed system, as opposed to the live image.

| Path | Contents | Installed to |
| --- | --- | --- |
| `configuration/sysctl/` | Desktop kernel tuning | `/etc/sysctl.d/` |
| `configuration/grub/` | Bootloader defaults, os-prober for Windows | `/etc/default/grub.d/` |
| `services/` | Planned and shipped systemd units | `/etc/systemd/system/` |
| `boot/` | Boot theme and splash assets | `/usr/share/plymouth/` |
| `kernel/` | Kernel configuration fragments | Build-time only |

`build/scripts/build-iso.sh` stages `configuration/` into the image. Files here
must be safe to apply on an installed system too: no absolute paths from the
build host, no assumptions about the live environment.
