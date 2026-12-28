# Rigel applications

Source manifests for the first-party Rigel application set. Each application is
declared as a `.rpk` package through its `rigel.toml`, using the schema defined
in `sdk/rigel-sdk/src/manifest.rs`.

## Status

Manifests only. No application source exists yet, so the `entrypoint` paths
point at files that will be created in Phase 6. CI parses and validates every
manifest, which keeps the declared package IDs, versions, permissions and
integration metadata honest as the applications are built.

| Directory | Package ID | Runtime | Notable permissions |
| --- | --- | --- | --- |
| `files` | `os.rigel.files` | QML | Read home, write documents, downloads and removable media |
| `settings` | `os.rigel.settings` | QML | Write config, read system, hardware classes |
| `terminal` | `os.rigel.terminal` | native | Read home |
| `code` | `os.rigel.code` | QML | Read home, write documents and config |
| `store` | `os.rigel.store` | QML | Network, read system |
| `monitor` | `os.rigel.monitor` | QML | Read system, hardware classes |
| `ai` | `os.rigel.ai` | QML | Network, read documents and pictures |

## Conventions

1. Package IDs are reverse-DNS under `os.rigel`.
2. Permissions are declared at the narrowest scope that lets the application do
   its job. `system` and `app-data` are read-only and cannot be escalated.
3. `requirements.rigel` starts at `>=0.1` and only rises when an application
   genuinely needs a newer platform API.
4. Icons are 256×256 and referenced by a path inside the package, never an
   absolute path or a URL.

## Building

The package builder and signing path are implemented in the SDK; the build
pipeline that turns these manifests plus sources into signed `.rpk` files is not
written yet. See `docs/packaging.md` for the format and `docs/roadmap.md` phase 6
for the plan.
