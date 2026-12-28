# Rigel Shell

The Rigel Shell is the visible desktop: menu bar, dock, desktop surface, control
center, spotlight search and mission control. It is written in QML and styled
exclusively from the Rigel design tokens.

## Status

Design-stage QML. The components render from supplied state and emit intent
signals, but no shell host process exists yet, so nothing is wired to real
compositor or platform data. See `docs/status.md` for the phase breakdown.

What exists today:

| File | Surface | Behaviour |
| --- | --- | --- |
| `qml/Theme.qml` | design tokens | Mirror of `branding/tokens/rigel.tokens.json` |
| `qml/MenuBar.qml` | top bar | Application menus, status items, clock |
| `qml/Dock.qml` | dock | Pinned and running applications, badges, hover zoom |
| `qml/Desktop.qml` | desktop | Wallpaper with fallback, desktop icons |
| `qml/ControlCenter.qml` | popover | Toggles and level sliders |
| `qml/Spotlight.qml` | overlay | Debounced search field with keyboard selection |
| `qml/MissionControl.qml` | overlay | Window previews and workspace strip |
| `qml/Main.qml` | harness | Static preview window for design review |

## Previewing

With a Qt 6 runtime installed:

```sh
qml desktop/shell/qml/Main.qml
```

The harness opens a plain window and is only useful for layout review. It does
not exercise Wayland layer-shell placement, fractional scaling or multi-output
behaviour, which are the responsibilities of the shell host.

## Design rules

1. Tokens come from `Theme.qml` only. No literal colours in surface files except
   translucent overlays that depend on what sits beneath them.
2. Surfaces never touch hardware. Network, Bluetooth, audio, brightness and
   power all arrive as properties from platform services and leave as intent
   signals.
3. Motion respects `Theme.reduceMotion`, which the shell host sets from the
   accessibility setting.
4. Every overlay dismisses on Escape and on click outside; every list is
   keyboard navigable.

## Wallpaper

The default wallpaper is `branding/wallpapers/rigel-vega.png`, a nebula over a
lake that matches the indigo identity. `Desktop.qml` loads it through
`Qt.resolvedUrl` for development and falls back to a flat background colour if
the image is missing, so a broken wallpaper never leaves a white screen.

## Not yet implemented

- Shell host process and D-Bus interfaces (`rigel.shell.Surface`, `rigel.platform.*`)
- Layer-shell anchoring and per-output placement
- Live window previews in the dock and mission control
- Menu bar integration with application-provided menus (DBusMenu)
- Accessibility tree exposure
