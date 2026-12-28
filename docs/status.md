# First release requirements — status

Tracking the exit requirements for the RigelOS 0.1 developer preview. "Verified"
means demonstrated on the reference machine from a build of this repository, not
that code exists.

| # | Requirement | State | Evidence |
| --- | --- | --- | --- |
| 1 | Boots from USB | Not started | ISO pipeline is configuration only |
| 2 | Installs to physical hardware | Not started | Calamares config unwritten beyond branding |
| 3 | Custom Wayland compositor works | Partial | `rigel-wm-core` window model unit tested; `rigel-compositor` exits with "backend not implemented", no Smithay surface yet |
| 4 | Custom Rigel desktop works | Not started | QML surfaces authored, no shell host process or session |
| 5 | Menu bar and dock work | Not started | Static QML rendered only in the preview harness |
| 6 | Windows can be moved and resized | Partial | Window/snap geometry logic unit tested in `rigel-wm-core`, no input path |
| 7 | Keyboard and mouse work | Not started | libinput integration pending |
| 8 | Graphics acceleration works | Not started | EGL/GBM renderer pending |
| 9 | Audio works | Not started | PipeWire configuration pending |
| 10 | Wi-Fi works on tested hardware | Not started | Firmware packaging pending |
| 11 | Bluetooth works on tested hardware | Not started | BlueZ configuration pending |
| 12 | Plug & Play detects USB devices | Partial | sysfs enumeration and matching implemented and tested, no daemon |
| 13 | Driver selection works | Partial | Resolver and installer transaction model tested, no UI wiring |
| 14 | Offline driver packages install | Not started | Store format defined, no packages built |
| 15 | Rigel applications launch | Not started | Manifests only |
| 16 | Windows installation preserved unless replaced | Not started | Installer partitioning policy unwritten |

## Known gaps that block Phase 1

1. No kernel configuration fragment has been validated against Debian 13.
2. live-build hooks reference packages that do not exist in a Rigel archive yet.
3. Calamares branding exists without a partitioning module configuration.
4. No signing key infrastructure for packages or the hardware database.

These are tracked as issues and are the next work items after the scaffold.
