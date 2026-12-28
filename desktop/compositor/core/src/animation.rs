//! Animation curves and a time-driven animatable value.
//!
//! The compositor drives animations from its own clock, so a stalled client
//! cannot hitch the shell. Easing here matches the motion tokens in
//! `branding/tokens/rigel.tokens.json`; `Spring` deliberately overshoots and
//! callers that clamp their output must do so explicitly.

/// Named easing curves from the Rigel design tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    /// Decelerating curve for entering elements.
    EaseOut,
    /// Standard curve for state changes.
    EaseInOut,
    /// Overshooting curve for playful attach/detach animations.
    Spring,
}

impl Easing {
    /// Samples the curve. `t` is clamped to 0..=1.
    ///
    /// The result is normally within 0..=1; [`Easing::Spring`] overshoots, which
    /// is the point of the curve, so consumers must not assume a unit range.
    pub fn sample(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::EaseOut => cubic_bezier(0.0, 0.0, 0.2, 1.0, t),
            Easing::EaseInOut => cubic_bezier(0.4, 0.0, 0.2, 1.0, t),
            Easing::Spring => cubic_bezier(0.34, 1.56, 0.64, 1.0, t),
        }
    }
}

/// Evaluates a CSS-style cubic bezier at `t` in x, returning the y value.
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    let bezier = |a: f64, b: f64, u: f64| {
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };

    // Newton iterations to invert x(u) = t, with a bisection-free fallback:
    // the derivative of a monotone cubic bezier with x controls in 0..=1 is
    // positive, so this converges quickly for our curves.
    let mut u = t;
    for _ in 0..8 {
        let error = bezier(x1, x2, u) - t;
        if error.abs() < 1e-7 {
            break;
        }
        let derivative = 3.0 * (1.0 - u).powi(2) * x1
            + 6.0 * (1.0 - u) * u * (x2 - x1)
            + 3.0 * u * u * (1.0 - x2);
        if derivative.abs() < 1e-7 {
            break;
        }
        u = (u - error / derivative).clamp(0.0, 1.0);
    }
    bezier(y1, y2, u)
}

/// A single scalar animation driven by explicit time steps.
///
/// The caller advances the animation with elapsed milliseconds from the
/// compositor clock; nothing here reads the system time, which keeps frame
/// pacing and tests deterministic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animation {
    from: f64,
    to: f64,
    duration_ms: f64,
    elapsed_ms: f64,
    easing: Easing,
}

impl Animation {
    pub fn new(from: f64, to: f64, duration_ms: f64, easing: Easing) -> Self {
        Animation {
            from,
            to,
            duration_ms: duration_ms.max(0.0),
            elapsed_ms: 0.0,
            easing,
        }
    }

    /// An animation that is already at its target, used when the user has
    /// requested reduced motion.
    pub fn immediate(to: f64) -> Self {
        Animation {
            from: to,
            to,
            duration_ms: 0.0,
            elapsed_ms: 0.0,
            easing: Easing::Linear,
        }
    }

    pub fn from(&self) -> f64 {
        self.from
    }

    pub fn to(&self) -> f64 {
        self.to
    }

    pub fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    pub fn easing(&self) -> Easing {
        self.easing
    }

    /// Linear progress in 0..=1, independent of the easing curve.
    pub fn progress(&self) -> f64 {
        if self.duration_ms <= 0.0 {
            1.0
        } else {
            (self.elapsed_ms / self.duration_ms).clamp(0.0, 1.0)
        }
    }

    /// The current eased value.
    pub fn value(&self) -> f64 {
        if self.duration_ms <= 0.0 {
            return self.to;
        }
        let eased = self.easing.sample(self.progress());
        self.from + (self.to - self.from) * eased
    }

    /// Advances the animation and returns the new value. Negative deltas are
    /// ignored rather than rewinding.
    pub fn tick(&mut self, delta_ms: f64) -> f64 {
        if delta_ms.is_finite() && delta_ms > 0.0 {
            self.elapsed_ms = (self.elapsed_ms + delta_ms).min(self.duration_ms);
        }
        self.value()
    }

    pub fn is_done(&self) -> bool {
        self.elapsed_ms >= self.duration_ms
    }

    /// Jumps to the end.
    pub fn finish(&mut self) {
        self.elapsed_ms = self.duration_ms;
    }

    /// Retargets the animation from its current value, for interrupted gestures.
    pub fn retarget(&mut self, to: f64, duration_ms: f64) {
        let current = self.value();
        self.from = current;
        self.to = to;
        self.duration_ms = duration_ms.max(0.0);
        self.elapsed_ms = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_hit_their_endpoints() {
        for easing in [
            Easing::Linear,
            Easing::EaseOut,
            Easing::EaseInOut,
            Easing::Spring,
        ] {
            assert!((easing.sample(0.0) - 0.0).abs() < 1e-6, "{easing:?} at 0");
            assert!((easing.sample(1.0) - 1.0).abs() < 1e-6, "{easing:?} at 1");
        }
    }

    #[test]
    fn linear_is_the_identity() {
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!((Easing::Linear.sample(t) - t).abs() < 1e-9);
        }
    }

    #[test]
    fn ease_out_front_loads_progress() {
        let value = Easing::EaseOut.sample(0.25);
        assert!(
            value > 0.25,
            "ease-out should be ahead of linear, got {value}"
        );
        assert!(value < 1.0);
    }

    #[test]
    fn spring_overshoots() {
        let peak = (0..=100)
            .map(|i| Easing::Spring.sample(i as f64 / 100.0))
            .fold(f64::MIN, f64::max);
        assert!(peak > 1.0, "spring should overshoot, peak was {peak}");
    }

    #[test]
    fn samples_are_clamped_outside_the_unit_interval() {
        assert_eq!(Easing::Linear.sample(-1.0), 0.0);
        assert_eq!(Easing::Linear.sample(2.0), 1.0);
    }

    #[test]
    fn animation_reaches_target() {
        let mut anim = Animation::new(0.0, 100.0, 200.0, Easing::EaseOut);
        assert_eq!(anim.value(), 0.0);
        assert!(!anim.is_done());

        anim.tick(100.0);
        let mid = anim.value();
        assert!(
            mid > 50.0,
            "eased midpoint should be past halfway, got {mid}"
        );

        anim.tick(100.0);
        assert!(anim.is_done());
        assert!((anim.value() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn tick_clamps_past_duration() {
        let mut anim = Animation::new(0.0, 10.0, 100.0, Easing::Linear);
        anim.tick(500.0);
        assert!(anim.is_done());
        assert_eq!(anim.progress(), 1.0);
        assert!((anim.value() - 10.0).abs() < 1e-6);
        // Further ticks do not overshoot.
        anim.tick(500.0);
        assert!((anim.value() - 10.0).abs() < 1e-6);
    }

    #[test]
    fn negative_and_nan_deltas_are_ignored() {
        let mut anim = Animation::new(0.0, 10.0, 100.0, Easing::Linear);
        anim.tick(-50.0);
        assert_eq!(anim.progress(), 0.0);
        anim.tick(f64::NAN);
        assert_eq!(anim.progress(), 0.0);
    }

    #[test]
    fn zero_duration_is_immediately_done() {
        let anim = Animation::new(0.0, 5.0, 0.0, Easing::Spring);
        assert!(anim.is_done());
        assert_eq!(anim.value(), 5.0);
        let immediate = Animation::immediate(3.0);
        assert!(immediate.is_done());
        assert_eq!(immediate.value(), 3.0);
    }

    #[test]
    fn retarget_starts_from_current_value() {
        let mut anim = Animation::new(0.0, 100.0, 100.0, Easing::Linear);
        anim.tick(50.0);
        assert!((anim.value() - 50.0).abs() < 1e-6);
        anim.retarget(0.0, 100.0);
        assert_eq!(anim.progress(), 0.0);
        assert!((anim.value() - 50.0).abs() < 1e-6);
        anim.tick(100.0);
        assert!((anim.value() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn finish_jumps_to_end() {
        let mut anim = Animation::new(0.0, 42.0, 1000.0, Easing::EaseInOut);
        anim.finish();
        assert!(anim.is_done());
        assert!((anim.value() - 42.0).abs() < 1e-6);
    }

    #[test]
    fn monotonic_curves_never_go_backwards() {
        for easing in [Easing::Linear, Easing::EaseOut, Easing::EaseInOut] {
            let mut previous = f64::MIN;
            for i in 0..=100 {
                let value = easing.sample(i as f64 / 100.0);
                assert!(value >= previous - 1e-9, "{easing:?} went backwards at {i}");
                previous = value;
            }
        }
    }
}
