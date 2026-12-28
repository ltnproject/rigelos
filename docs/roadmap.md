# RigelOS roadmap

Each phase has an exit criterion that can be demonstrated on hardware, not a
checklist of merged code. Phases may overlap, but a phase is not "done" until
its criterion holds on the reference machine.

Reference machine: AMD Ryzen desktop, AMD RDNA GPU, NVMe storage, USB Bluetooth
adapter (TP-Link UB400), Intel Wi-Fi 6 card. A second Intel laptop is used for
suspend, touchpad and battery validation.

## Phase 1 — Foundation

Produce a bootable Debian-based image with the Rigel identity, no custom desktop
yet.

- live-build configuration producing a hybrid ISO (`build/live-build/`).
- Calamares install to physical hardware with GRUB, ext4, LUKS optional.
- Preserve an existing Windows installation unless replacement is chosen.
- First boot reaches a plain Wayland session (weston or sway as a placeholder).

Exit criterion: ISO written to USB boots on the reference machine and installs
a system that reboots into a graphical session with working keyboard, mouse and
network.

## Phase 2 — Custom compositor

- `rigel-compositor` handles DRM/KMS output, libinput seats, xdg-shell clients.
- `rigel-wm-core` provides workspaces, window stack, snapping and animations.
- Multi-monitor hotplug, fractional-free integer scaling, fullscreen.
- Launch and manage `weston-terminal`-class clients to prove the protocol
  surface before the shell exists.

Exit criterion: two arbitrary Wayland clients run side by side, can be moved,
resized, snapped and moved between workspaces, with hardware-accelerated
rendering at the panel's native resolution.

## Phase 3 — Rigel Shell

- Menu bar with application menus, status items, clock, control center toggle.
- Floating centered dock with pinned and running applications and previews.
- Desktop with wallpaper and icons; window decorations drawn by the compositor.
- Launcher and Spotlight (application, file, calculator, settings search).

Exit criterion: the desktop is usable without a terminal — launch, switch and
close applications entirely through the shell.

## Phase 4 — System experience

Control Center (Wi-Fi, Bluetooth, audio, brightness, battery, power mode,
displays), Settings application, notification center, Mission Control, lock
screen with authentication through PAM.

Exit criterion: every Control Center toggle changes real system state and
survives a reboot.

## Phase 5 — Hardware platform

- `rigel-pnpd` hot-plug handling over udev, device manager UI, diagnostics.
- Hardware database with signed entries and per-device driver recommendations.
- Driver store with versioned, signed, dependency-checked packages and
  transactional install/rollback.

Exit criterion: plugging an unknown USB device produces a correct
identification, a matching driver recommendation, and a clean install or an
explicit "no driver available" report — with no manual terminal work.

## Phase 6 — Driver compatibility

Extended Linux driver repository, vendor driver integration, Windows driver
compatibility research per class, USB Bluetooth validation including the TP-Link
UB400.

Exit criterion: the documented compatibility matrix is reproduced by an
automated harness for every "supported" row.

## Phase 7 — Application ecosystem

Rigel SDK stabilised, Rigel Files, Settings, Store, Code and Monitor shipped as
`.rpk` packages built by the SDK, with a working store install/update path.

Exit criterion: a third-party developer can build, sign and install a Rigel
application using only the published SDK and documentation.

## Phase 8 — Release

Reproducible ISO builds, installer matrix testing, hardware compatibility
testing, security audit, `v0.1` developer preview.

Exit criterion: two independent builds of the same tag produce identical
checksums, and the first-release requirements in `docs/status.md` are all
satisfied on the reference machine.
