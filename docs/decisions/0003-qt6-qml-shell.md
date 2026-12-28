# ADR 0003 — Qt 6 / QML for the shell

- Status: accepted
- Date: 2026-12-28

## Context

The shell (menu bar, dock, control center, spotlight, mission control) is a
high-churn UI surface with animation, blur and layering. Options were QML,
GTK4, a Rust-native toolkit (iced, egui, Slint), or a web-tech shell.

## Decision

Qt 6 with QML for shell and first-party applications.

## Rationale

- QML gives declarative layout and animation with a mature Wayland client path.
- Qt 6 is packaged in Debian, licensed LGPLv3 for our use, and has tooling for
  designer/developer handoff.
- Iced and egui lack the accessibility and text-input maturity a desktop shell
  needs; a web-tech shell would make startup and memory worse than the problem
  it solves.
- Keeping the shell in QML and the compositor in Rust keeps a clean boundary:
  the shell is an ordinary client with privileged protocols.

## Consequences

- Two languages and two build systems in the desktop stack; CI must build both.
- QML performance requires care: list virtualization for launcher results,
  no per-frame JS, effect usage audited.
- Qt's Wayland integration is used only for client-side surfaces; the
  compositor is not Qt-based.

## Revisit if

QML cannot hit the shell's frame budget with blur enabled on reference hardware,
or Qt's licensing changes in a way that affects redistribution.
