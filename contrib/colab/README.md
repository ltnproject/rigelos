# Running RigelOS in Google Colab

A browser-accessible way to boot the pre-alpha image without installing anything.

## Steps

1. Open [Google Colab](https://colab.research.google.com/) and upload
   `rigelos-colab.ipynb` (File → Upload notebook), or paste the two code cells
   into a new notebook.
2. Run the first cell. It installs QEMU and noVNC, downloads the release image
   (~1.1 GB) and the Cloudflare tunnel client.
3. Run the second cell. It boots the image, starts the VNC bridge and prints a
   temporary URL.
4. Open the printed URL. The GRUB menu appears first, then the image boots to a
   console login. Log in as `user` with no password.

## What to expect

| Item | Reality |
| --- | --- |
| Boot time | Several minutes: Colab's free tier has no KVM, so QEMU emulates the CPU |
| Session | Text console only; the Rigel shell is not in this image |
| Login | `user`, no password (Debian live default) |
| Networking inside the VM | Usermode networking, outbound only, no inbound |
| Lifetime | Everything dies when the Colab runtime is recycled |

## Troubleshooting

- **Blank screen after connecting:** the image is still booting. Wait, then
  reload the noVNC page.
- **Tunnel link does not open:** free `trycloudflare.com` tunnels are rate
  limited. Re-run the second cell to get a new URL.
- **QEMU exits immediately:** read `/content/qemu.log` in the Colab file browser.
- **Slow input:** expected under software emulation. Use the booted console for
  simple checks, not for performance testing.

## Why not a hosted demo

A public, always-on VM of a pre-alpha image would be an unpatched Debian system
on the internet with a passwordless account. A per-user Colab VM that only that
user can reach through an ephemeral tunnel is the honest way to let people try it.
