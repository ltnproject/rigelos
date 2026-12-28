//! Rigel compositor.
//!
//! Stage 0 of `rigel-compositor`: the session-facing plumbing that can be built
//! and tested today, plus a hardware probe that tells an operator whether a
//! machine could host the compositor at all.
//!
//! The Wayland and DRM backends are not implemented. Per
//! `docs/decisions/0002-smithay-compositor.md` they will be built on Smithay,
//! and this crate intentionally does not contain half-written Smithay calls that
//! cannot be compiled or tested in CI. Window policy already lives in
//! `rigel-wm-core`, which is complete and tested; the backend will translate
//! Wayland and libinput events into calls on that model.

pub mod probe;

pub use probe::{probe, ProbeEnvironment, ProbeReport, Verdict};
