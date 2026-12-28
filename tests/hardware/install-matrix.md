# Install and hardware verification matrix

Every row must pass on real hardware before the corresponding requirement in
`docs/status.md` can move off "Not started". None of these have been run.

## Boot and install

| # | Scenario | Expected | State |
| --- | --- | --- | --- |
| 1 | UEFI boot from USB, Secure Boot off | Live desktop reaches the shell | Not run |
| 2 | UEFI boot, Secure Boot on | Firmware refuses or warns clearly; no silent hang | Not run |
| 3 | Legacy BIOS boot | Live session starts | Not run |
| 4 | Install to empty disk, UEFI | Boots to installed system, GRUB entry present | Not run |
| 5 | Install alongside Windows 11 | Windows entry still boots after install; BitLocker untouched | Not run |
| 6 | Install replacing Windows, explicit choice | Only after confirmation, Windows removed | Not run |
| 7 | Install with LUKS full-disk encryption | Passphrase prompt at boot, system unlocks | Not run |
| 8 | Install on NVMe and on SATA | Both boot | Not run |
| 9 | Interrupted install (power loss mid-copy) | Installer reports failure, disk left in known state | Not run |

## Hardware classes

| Class | Check | State |
| --- | --- | --- |
| AMD GPU | Compositor starts on amdgpu, no firmware warnings | Not run |
| Intel graphics | Compositor starts on i915, external display works | Not run |
| NVIDIA proprietary | Driver installs with confirmation, reboot required, nouveau blacklisted | Not run |
| Wi-Fi | Associates with WPA2 and WPA3 networks, survives suspend | Not run |
| Bluetooth | Pairs with headset and mouse, audio routes | Not run |
| Audio | PipeWire output and microphone input, hotplug | Not run |
| Touchpad | Two-finger scroll, tap-to-click, palm rejection | Not run |
| Printer | CUPS discovers a network printer, test page prints | Not run |
| Scanner | SANE finds a USB scanner, preview scan works | Not run |
| Webcam | Video capture at 1080p30 | Not run |
| Game controller | Detected over USB and Bluetooth, inputs read | Not run |
| Suspend and resume | Resume from lid close, no GPU hang | Not run |

Record results with the machine model, firmware version, kernel version and the
image checksum; a pass without those details cannot be reproduced.
