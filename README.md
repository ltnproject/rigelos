# RigelOS

RigelOS is a Debian-based operating system built around the **Rigel Desktop
Environment (RDE)** — a from-scratch Wayland desktop with its own compositor,
shell, hardware platform, installer and application ecosystem.

The design goal is a macOS-inspired interaction model with a fully original
Rigel identity, running on standard Linux hardware with Windows-like plug and
play behaviour.

```
        RigelOS 0.1 "Vega"  ·  developer preview, pre-alpha
```

## Status

This repository is an early scaffold. The table below is the honest state of
each component, not an aspiration.

| Area | Component | State |
| --- | --- | --- |
| Hardware | `rigel-pnp` device enumeration, hardware ID matching, driver store resolver | Implemented, unit tested (sysfs fixtures) |
| SDK | `.rpk` package format, manifests, permissions, signing | Implemented, unit tested |
| Compositor | `rigel-wm-core` window/workspace/animation model | Implemented, unit tested |
| Compositor | Smithay Wayland backend (`rigel-compositor`) | Skeleton, does not render yet |
| Shell | Qt 6 / QML menu bar, dock, control center, spotlight | Static QML, not wired to a session |
| Build | Debian live-build ISO pipeline, Calamares config | Config present, ISO not yet produced |
| Apps | Rigel Files / Settings / Terminal / Code / Store / Monitor / AI | Manifests and QML shells only |
| Runtime | `rigel-session`, service supervision | Design notes only |

Nothing here boots yet. See [`docs/roadmap.md`](docs/roadmap.md) for the path to
a bootable image and [`docs/status.md`](docs/status.md) for the precise gap
list against the first-release requirements.

## Architecture at a glance

```
┌──────────────────────────────────────────────────────────────┐
│ Rigel applications (.rpk, Rigel/QML)                         │
├──────────────────────────────────────────────────────────────┤
│ Rigel Shell (Qt 6 / QML)   menu bar · dock · spotlight · CC  │
├──────────────────────────────────────────────────────────────┤
│ rigel-compositor (Rust, Smithay)  →  Wayland, DRM/KMS, EGL   │
├──────────────────────────────────────────────────────────────┤
│ Rigel services  window · session · settings · notification   │
│                 power · application                          │
├──────────────────────────────────────────────────────────────┤
│ Rigel PnP + Driver Store (Rust)  →  udev · sysfs · APT       │
├──────────────────────────────────────────────────────────────┤
│ Debian 13 stable · Linux kernel · systemd · PipeWire · Mesa  │
└──────────────────────────────────────────────────────────────┘
```

Key decisions are recorded as ADRs in [`docs/decisions/`](docs/decisions/).

## Repository layout

| Path | Contents |
| --- | --- |
| `build/` | live-build configuration, ISO scripts, package staging |
| `system/` | boot, kernel config fragments, systemd units, system configuration |
| `hardware/` | Rigel PnP, driver store, firmware lists, compatibility matrix |
| `desktop/compositor` | Smithay-based Wayland compositor and its testable core |
| `desktop/shell`, `desktop/dock`, ... | QML shell components |
| `applications/` | Native Rigel applications |
| `sdk/` | Rust SDK: manifests, `.rpk` packages, permissions, signing |
| `installer/` | Calamares configuration and Rigel driver-selection module |
| `branding/` | Logo, colour tokens, typography |
| `tests/` | Image, hardware and integration test definitions |

## Building

### Rust components

```sh
cargo test --workspace          # core, pnp, sdk, wm-core
cargo clippy --workspace -- -D warnings
cargo fmt --all -- --check
```

The compositor binary is excluded from the default workspace build because it
needs Wayland, EGL and libinput development headers plus a Smithay-compatible
toolchain:

```sh
sudo apt install libwayland-dev libegl1-mesa-dev libinput-dev libudev-dev \
                 libgbm-dev libpixman-1-dev libxkbcommon-dev
cargo build -p rigel-compositor
```

### ISO

```sh
sudo build/scripts/build-iso.sh          # produces build/out/rigelos-*.iso
```

Requires `live-build` on a Debian 13 host (or the provided container). The
pipeline is documented in [`docs/iso-build.md`](docs/iso-build.md).

## Hardware and driver policy

RigelOS ships Linux kernel drivers, firmware and vendor Linux drivers. Windows
drivers are **not** loadable in Linux; the Rigel Driver Compatibility project
researches per-class translation, and any such support is opt-in, sandboxed and
never loaded automatically. See [`docs/driver-compatibility.md`](docs/driver-compatibility.md).

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`docs/security.md`](docs/security.md).
Commits follow Conventional Commits; `cargo fmt`, `clippy` and tests must pass.

## License

Apache License 2.0. See [`LICENSE`](LICENSE). The Rigel name, logo and visual
identity are project trademarks; see [`branding/README.md`](branding/README.md).
