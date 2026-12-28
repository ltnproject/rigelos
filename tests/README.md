# Tests

Three layers, each answering a different question.

| Layer | Location | Question | Runs in CI |
| --- | --- | --- | --- |
| Unit and integration | `sdk/*/tests`, `hardware/pnp/tests`, `desktop/compositor/core` | Does the logic do what it claims? | Yes, `cargo test --workspace` |
| Repository validation | `sdk/rigel-sdk/tests/repository_manifests.rs`, `hardware/pnp/tests/repository_hwdb.rs` | Are the shipped manifests and hardware database still valid? | Yes |
| Image and hardware | `tests/images`, `tests/hardware` | Does the built system boot, install and drive real hardware? | No, requires machines |

The repository-validation tests are the reason a malformed `rigel.toml` or an
unsupported driver entry with an installable package fails the build instead of
shipping.

## What is not tested yet

- No ISO has been built, so nothing validates the live-build configuration.
- The installer has never run; `tests/hardware/install-matrix.md` describes the
  matrix that must pass before "installs to physical hardware" can be marked
  verified.
- QML surfaces are not syntax-checked in CI because no Qt runtime is installed
  in the workflow. Adding a `qmllint` job is tracked in the Phase 3 work.
