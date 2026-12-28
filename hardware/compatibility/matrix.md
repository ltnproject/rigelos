# Hardware compatibility matrix

The support tiers below are defined in
[`docs/hardware-support-policy.md`](../../docs/hardware-support-policy.md). This
matrix is the claim RigelOS makes about each hardware class.

**Every row is untested.** Nothing in this repository has been booted on the
hardware it describes. Rows are marked with the tier the project intends to
reach, and the tier is only earned by a recorded pass in
`tests/hardware/install-matrix.md`.

| Class | Intended tier | Driver path | Verified |
| --- | --- | --- | --- |
| AMD GPUs (GCN and newer) | Core | `amdgpu`, Mesa RADV | No |
| Intel integrated graphics | Core | `i915`/`xe`, Mesa ANV | No |
| NVIDIA GPUs, open driver | Extended | `nouveau` | No |
| NVIDIA GPUs, proprietary | Vendor | `nvidia-driver`, opt-in | No |
| AMD and Intel CPUs, microcode | Core | `intel-microcode`, `amd64-microcode` | No |
| Intel wireless | Core | `iwlwifi` plus firmware | No |
| Realtek wireless | Extended | `rtw88`/`rtw89` plus firmware | No |
| Ethernet | Core | In-tree drivers | No |
| USB storage and HID | Core | In-tree | No |
| NVMe and SATA storage | Core | In-tree | No |
| Audio (HDA and USB) | Core | ALSA, PipeWire | No |
| Bluetooth | Core | BlueZ | No |
| Webcams | Extended | `uvcvideo` | No |
| Printers | Extended | CUPS plus vendor drivers | No |
| Scanners | Extended | SANE backends | No |
| Touchpads | Core | `hid-multitouch`, libinput | No |
| Game controllers | Extended | `hid-generic`, `xpad` | No |

## Known unsupported

| Hardware | Why |
| --- | --- |
| Historic AMD Catalyst (`fglrx`) era GPUs | Driver removed from Linux; no replacement path |
| Devices requiring Windows-only kernel drivers | Windows drivers cannot load in Linux; see [`docs/driver-compatibility.md`](../../docs/driver-compatibility.md) |
| Secure Boot signed third-party modules | Module signing infrastructure not implemented |

## How a row earns a tier

1. The device or a representative sample is tested on a built image.
2. The result is recorded with machine model, firmware and kernel version.
3. The hardware database entry cites the test record.
4. Only then does the matrix row change from "No" to a dated pass.

Downgrading is equally deliberate: a regression that cannot be fixed before a
release moves the row down rather than being left as an optimistic claim.
