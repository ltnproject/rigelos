# ADR 0002 — Smithay for the Wayland compositor

- Status: accepted
- Date: 2026-12-28

## Context

RDE needs its own compositor: window management, animation, workspace behaviour
and shell integration that no existing compositor exposes as policy-free
primitives. Building on `wlroots` means C, and its session/DRM code is hard to
reuse without adopting its compositor model. Writing raw libwayland from scratch
is months of protocol plumbing before the first pixel.

## Decision

Build `rigel-compositor` in Rust on Smithay, with all window policy in a
separate, display-free crate (`rigel-wm-core`).

## Rationale

- Smithay provides Wayland protocol objects, DRM/KMS session handling, libinput
  seats, and a GL renderer without imposing window policy.
- Rust's ownership model suits a compositor that must never block on a client
  and must survive malformed protocol input.
- Keeping policy in `rigel-wm-core` makes snapping, workspace and animation
  logic unit-testable in CI with no GPU.

## Consequences

- We track Smithay git rather than a stable release; upgrades are deliberate and
  tested. API churn is a real cost and is budgeted.
- Compositor bugs are our bugs. There is no upstream compositor to blame.
- The build needs Wayland, EGL, GBM, libinput and udev development headers.

## Revisit if

Smithay's maintenance stalls for more than two release cycles, or its renderer
cannot meet the frame budget on reference hardware.
