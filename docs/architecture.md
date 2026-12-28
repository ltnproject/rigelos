# RigelOS architecture

## Layers

RigelOS is a Debian 13 stable user space with a replaced desktop stack. Each
layer below only depends on the layer under it, with one deliberate exception:
applications may talk to Rigel services directly, but never to the compositor's
private state.

1. **Kernel and firmware** — stock Debian kernel plus Rigel kernel config
   fragments (`system/kernel/`), `linux-firmware`, and vendor firmware blobs
   distributed through the driver store.
2. **Platform services** — udev, systemd, NetworkManager, PipeWire/WirePlumber,
   BlueZ, CUPS, elogind. Rigel does not fork these; it configures and fronts
   them.
3. **Rigel PnP** (`rigel-pnp`) — enumerates devices from sysfs, resolves
   hardware IDs against the hardware database, chooses drivers, and drives
   installation through a transactional installer with rollback.
4. **Compositor** (`rigel-compositor`) — a Smithay-based Wayland compositor
   owning DRM/KMS outputs, EGL rendering, libinput seats, and the window model.
   All policy-free window logic lives in `rigel-wm-core` so it is testable
   without a display server.
5. **Session services** — `rigel-session` launches the compositor and shell,
   supervises Rigel services, and implements logind session semantics.
   Services communicate over a private D-Bus name (`os.rigel.*`) plus a typed
   local socket for high-rate data (window geometry, previews).
6. **Shell** — Qt 6/QML. The shell is a normal Wayland client with privileged
   protocols: layer-shell for the menu bar, foreign-toplevel for window lists,
   and its own `rigel-shell-v1` protocol for dock and mission control control.
7. **Applications** — `.rpk` packages written in Rigel (compiled to native code
   with the Rigel SDK) or QML for tooling surfaces.

## Process model

| Process | Owns | Failure behaviour |
| --- | --- | --- |
| `rigel-compositor` | DRM, input, window state | Session ends; logind restarts session |
| `rigel-shell` | Menu bar, dock, desktop, overlays | Restarted by `rigel-session`; windows survive |
| `rigel-pnpd` | Device events, driver installs | Degrades to no hot-plug handling |
| `rigel-settingsd` | Settings schema, persistence | Settings UI shows read-only state |
| `rigel-notifyd` | Notification bus, history | Notifications dropped, logged |

The compositor never blocks on a client. Driver installation never runs inside
the compositor or shell process; it is a separate privileged service with a
narrow D-Bus interface, so a hung installer cannot freeze the desktop.

## Rendering

- Outputs are driven through DRM/KMS with EGL on GBM buffers.
- Clients render into dmabufs where supported; the compositor falls back to
  shared-memory buffers for software clients.
- Frame pacing uses presentation feedback; animations are driven by the
  compositor clock, not by client timers, so a stalled client cannot stutter the
  shell.
- Damage tracking is per-surface with a conservative full-output fallback until
  the renderer proves correct under the visual regression suite.

## Why these choices

See the ADRs in `docs/decisions/`: Debian base, Smithay, Qt 6/QML, Rust, and
the `.rpk` package format. Each records the alternatives that were rejected and
the conditions under which the decision should be revisited.
