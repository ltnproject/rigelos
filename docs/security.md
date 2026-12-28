# Security model

## Threat model

RigelOS assumes:

- The user is the owner of the machine and may install software deliberately.
- Network-delivered packages and driver metadata are untrusted until verified.
- A compromised application must not gain the user's whole home directory,
  the session bus, or the ability to install drivers.
- Physical attackers are out of scope except for disk encryption, which is
  offered at install time.

## Boundaries

| Boundary | Mechanism |
| --- | --- |
| Application → filesystem | Manifest permissions enforced by the Rigel runtime; per-app data directory by default |
| Application → session | Private D-Bus by default; access to `os.rigel.*` services is granted per permission |
| Application → hardware | No raw device access without an explicit `hardware` permission and a device-class grant |
| Shell → compositor | Privileged Wayland protocols restricted to the shell's client credentials |
| Anyone → driver install | Root service with signed packages, explicit confirmation, recorded rollback |
| Package → system | Ed25519 signature over the manifest digest, publisher allow-list |

## Signing keys

- **Release key** signs ISOs and the package index. Offline, hardware-backed.
- **Publisher keys** sign `.rpk` packages. The store ships a small allow-list;
  users may add keys, with a warning.
- **Hardware database key** signs device records and driver recommendations.
  Separate from release signing so a database update cannot ship code.
- **Driver packages** are signed by their builder and countersigned by the
  release key before entering the store.

Keys live in `system/configuration/keys/` as public keys only. Private keys are
never in this repository.

## Anti-patterns rejected

- Auto-loading kernel modules from third-party packages on hotplug.
- Running Windows drivers in kernel space.
- Treating a signature as a sandbox: signed packages still get permissions
  enforced.
- Shipping a package manager that installs without showing what will change.

## Reporting

Security issues should be reported privately to the maintainers rather than as
public issues. A formal disclosure policy and PGP key will be published before
the first developer preview; until then, open a minimal issue asking for a
private channel without disclosing details.
