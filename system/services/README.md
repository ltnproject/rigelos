# Rigel system services

## Status

No Rigel-specific systemd unit is shipped yet. This is deliberate: every unit in
this directory would need a binary that does not exist, and installing a unit
whose executable is missing produces a failed unit on every boot, which trains
users to ignore errors.

What the image enables today is configured by
`build/live-build/config/hooks/0100-rigel-services.chroot`: NetworkManager,
BlueZ and CUPS, all of which are upstream Debian units.

## Planned units

| Unit | Owner | Purpose | Blocked on |
| --- | --- | --- | --- |
| `rigel-pnpd.service` | hardware platform | Watch udev for hot-plug events, match against the hardware database, offer drivers | Daemon binary and D-Bus interface |
| `rigel-session.service` | desktop | Start the compositor, shell and session services as one user session | Compositor backend |
| `rigel-settingsd.service` | desktop | Own theme, appearance and input settings as a single source of truth | Settings schema |
| `rigel-notifyd.service` | desktop | Notification routing and history | Shell host |
| `rigel-stored.service` | applications | Package installation queue with signature verification | Store backend |

## Rules for adding units here

1. A unit may only be added in the same change as the binary it starts and a
   test that the unit reaches `active`.
2. Units run with the narrowest sandboxing systemd offers that the service still
   works under: `ProtectSystem=strict`, `ProtectHome=read-only`, `PrivateTmp=yes`
   and an explicit `ReadWritePaths` list.
3. Hardware-touching services never run as root unless the kernel interface
   requires it, and never load kernel modules on their own; module loading goes
   through the driver installer with user confirmation.
