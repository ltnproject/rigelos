# `.rpk` package format

`.rpk` is RigelOS's native application package. It is deliberately simple: a
zstd-compressed tar archive with a fixed layout and a detached signature.

## Layout

```
app.rpk
├── rigel.toml            application manifest (required, first entry)
├── signature.ed25519     detached signature over the manifest digest (optional)
├── bin/                  native executables, architecture-specific
├── lib/                  shared libraries private to the application
├── share/                data, icons, translations
├── qml/                  QML modules for shell-integrated apps
└── meta/
    ├── files.json        path → sha256 for every payload file
    └── build.json        builder version, target triple, source commit
```

Rules:

- `rigel.toml` must be the first archive entry so the store can inspect a
  package without decompressing the payload.
- Paths are relative, use `/`, and may not contain `..`, absolute prefixes, or
  symlinks escaping the package root. The SDK rejects these at build and read
  time.
- `meta/files.json` covers every entry except itself and the signature.

## Manifest

```toml
[package]
id = "os.rigel.files"          # reverse-DNS, lowercase, [a-z0-9.-]
name = "Rigel Files"
version = "0.1.0"              # semver
kind = "application"           # application | service | runtime | theme | driver
architecture = "x86_64"        # or "any"
runtime = "rigel"              # rigel | qml | native
entrypoint = "bin/rigel-files"

[requirements]
rigel = ">=0.1"
memory_mb = 256
display = true

[permissions]
filesystem = ["home:read", "home:write", "removable:read"]
network = false
notifications = true
hardware = []

[integration]
categories = ["Utility"]
mime_types = ["inode/directory"]
```

## Signing

The signature is Ed25519 over the SHA-256 digest of the manifest file. The
store trusts a small set of publisher keys configured in
`system/configuration/rigel-store.toml`. Unsigned packages install only when the
user enables developer mode; the UI states that clearly.

Signing does not replace sandboxing. Permissions in the manifest are enforced by
the Rigel runtime, and a signed package still cannot exceed its declared
permissions.

## Versioning and upgrades

- Versions are semver; the store refuses downgrades unless explicitly requested.
- `rigel.toml` may declare `[requirements] rigel = ">=x.y"`; the store blocks
  installation on an incompatible system rather than failing at launch.
- Application data lives under `~/.local/share/<id>` and is never touched by
  package upgrade or removal unless the user chooses to delete it.
