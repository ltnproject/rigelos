# Rigel Driver Compatibility (RDC)

## The honest starting point

A Windows driver is a PE binary that calls the Windows kernel API (WDM, KMDF,
UMDF) and expects Windows kernel objects, IRP dispatch, the Windows PnP and power
manager, and a specific ABI for every structure it touches. Linux has none of
these. `ndiswrapper` worked only for a narrow class of NDIS 5.x network drivers,
was abandoned, and never covered graphics, audio or storage.

Therefore: **Windows drivers cannot be run on Linux as a general strategy.** Any
RDC work must be scoped per driver class, justified by a concrete device gap, and
measured against the cost of the alternatives.

## Decision framework

For a device with no usable Linux driver, options are evaluated in this order:

1. **Upstream or backport a Linux driver.** Preferred. Sustainable, no
   compatibility layer, benefits every distribution.
2. **Vendor Linux driver.** Acceptable when licensed for redistribution; wrapped
   in a signed package with DKMS rebuilds.
3. **Userspace reimplementation of the device protocol.** Viable for simple
   devices (HID, some printers/scanners via CUPS/SANE, USB audio class). Many
   "Windows-only" peripherals are class-compliant and already work.
4. **VM with device passthrough.** For devices that only need occasional use and
   tolerate latency (scanners, some USB radio hardware). Runs the vendor's
   Windows driver inside a VM with VFIO passthrough. This is the only place a
   Windows driver legitimately executes, and it is opt-in.
5. **Research a compatibility shim.** Only for a specific class where 1–4 fail
   and demand is demonstrated. Requires a written design, a threat model, and a
   maintenance commitment.

## Research scope (current)

| Class | Status | Notes |
| --- | --- | --- |
| USB Bluetooth | Investigating | Most controllers are class-compliant via `btusb`; vendor Windows stacks are not portable. Focus on firmware and `btusb` quirks instead. |
| USB Wi-Fi | Investigating | NDIS drivers out of scope. Focus on `mt76`, `rtw88`, `rtw89`, `iwlwifi` coverage and firmware packaging. |
| Printers / scanners | Viable | CUPS and SANE cover most devices; Windows-only features handled by driverless IPP where possible. |
| GPU | Out of scope | No shim is credible. Support means vendor Linux drivers or Mesa. |
| Audio | Out of scope | Class-compliant USB audio and HDA cover the space. |
| Storage | Out of scope | Kernel drivers only. |

## If a shim is ever built

Non-negotiable requirements:

- Runs in a userspace process or a dedicated VM, never as an in-kernel binary
  translator.
- Signed, versioned, and installed only by explicit user action with the source
  and driver hash shown.
- Cannot be auto-loaded by device hotplug.
- Fails closed: a crashed shim must not take down the device bus or the session.
- Documented as experimental with a per-device test record.

## Validation: TP-Link UB400

The UB400 is a CSR-based USB Bluetooth 4.0 adapter. It is expected to work
through `btusb` without any Windows driver. Phase 6 validates:

- enumeration and firmware load,
- pairing with a keyboard and a headset,
- suspend/resume reconnection,
- throughput and latency sanity versus a reference adapter.

If it works with `btusb`, the correct outcome is a hardware database entry
marking it Core — not a compatibility layer.
