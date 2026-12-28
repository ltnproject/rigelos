# Contributing

## Before you start

RigelOS is pre-alpha. The most useful contributions right now are in the
testable cores — `rigel-pnp`, `rigel-sdk`, `rigel-wm-core` — and in build
reproducibility, not in visual polish.

## Ground rules

- Every behaviour change needs a test that fails without it.
- No new dependency without a licence check and a reason in the pull request.
- No vendored binaries. Firmware and drivers enter through the driver store
  process, not through a commit.
- Do not claim hardware support you have not tested on that hardware.
- Keep the compositor policy-free: window behaviour belongs in `rigel-wm-core`.

## Workflow

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Commits use Conventional Commits (`feat(pnp):`, `fix(wm-core):`, `docs:`). One
logical change per commit. Pull requests describe the problem, the approach, and
what was tested, including hardware when relevant.

## Code style

- Rust: rustfmt defaults, no `unsafe` without a `// SAFETY:` comment, errors via
  `thiserror`, no `unwrap` outside tests.
- QML: components in PascalCase files, one component per file, tokens from the
  theme singleton rather than literal colours.
- Shell scripts: `set -euo pipefail`, quote expansions, check destructive
  operations twice.

## Review

Two approvals are required for changes to `system/`, `installer/`, key handling,
or anything that runs as root. Everything else needs one.
