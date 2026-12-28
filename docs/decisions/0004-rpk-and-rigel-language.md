# ADR 0004 — `.rpk` packages and the Rigel language

- Status: accepted
- Date: 2026-12-28

## Context

RigelOS promises a native application ecosystem with a native packaging format
and language. Two questions: should applications be packaged as `.deb`, and
should Rigel be a new language at all?

## Decision

Native applications ship as `.rpk` (zstd tar with a manifest and Ed25519
signature). System components continue to ship as `.deb`. Rigel is the
first-party application language, compiled by the Rigel SDK; QML remains
available for UI-only tools, and `.rpk` can carry native binaries.

## Rationale

- `.deb` couples applications to the distribution's package database and
  requires root to install. Applications need per-user installation, declared
  permissions, and store-driven updates.
- A manifest-first format lets the store show permissions and requirements
  before install, which `.deb` maintainer scripts cannot express.
- A dedicated language is justified only if it buys safety and simplicity over
  C++/Rust for application authors. Rigel is specified as a small, memory-safe
  language with first-class UI and async I/O; it compiles to native code and
  exposes the SDK through stable bindings. See `sdk/rigel-lang/SPEC.md`.

## Consequences

- Two package formats to maintain. Clear rule: system = `.deb`, application =
  `.rpk`.
- The compiler is a large, long-lived project with a bus factor problem; the
  SDK must keep QML and native Rust application paths viable in the meantime.
- Signing infrastructure is required before the store can ship anything.

## Revisit if

The language does not reach a usable 1.0 by Phase 7, in which case applications
ship as native Rust/QML in `.rpk` and the language becomes an optional
convenience.
