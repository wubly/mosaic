use std::time::{Duration, Instant};

const SUBSTEP: f32 = 1.0 / 240.0;

/// Length of the fade and slide for overlays, panels and toasts.
pub const OVERLAY_MS: u64 = 200;

/// `MOSAIC_REDUCED_MOTION=1` snaps every spring and tween to its target.
pub fn reduced_motion() -> bool {
    std::env::var_os("MOSAIC_REDUCED_MOTION").is_some_and(|v| v == "1")
}

/// `MOSAIC_SLOW_MOTION=10` stretches the in-tree motion (`widgets::appear`) ten times, for
/// looking at an animation frame by frame.
pub fn slow_motion() -> f32 {
    static FACTOR: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *FACTOR.get_or_init(|| {
        std::env::var("MOSAIC_SLOW_MOTION")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|f| *f > 0.0)
            .unwrap_or(1.0)
    })
}

/// Solves a CSS cubic-bezier at progress `x`.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let coord = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if coord(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    coord(y1, y2, (lo + hi) / 2.0)
}

/// A damped spring with the same parameters as framer-motion (`mass = 1`).
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(value: f32, stiffness: f32, damping: f32) -> Self {
        Spring {
            value,
            velocity: 0.0,
            target: value,
            stiffness,
            damping,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
        if reduced_motion() {
            self.value = target;
            self.velocity = 0.0;
        }
    }

    pub fn is_settled(&self) -> bool {
        self.velocity.abs() < 0.01 && (self.value - self.target).abs() < 0.001
    }

    /// Semi-implicit Euler in fixed 1/240 s substeps.
    pub fn step(&mut self, dt: Duration) {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return;
        }
        let before = self.value;
        let mut left = dt.as_secs_f32().min(0.1);
        while left > 0.0 {
            let h = left.min(SUBSTEP);
            let force = -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
            left -= h;
        }
        // Far from zero (a scroll offset in the thousands) the last sliver of motion is smaller
        // than f32 can add, so the value stops changing a hair short of the target with a crawl
        // of velocity left. It would never count as settled and keep the frames running.
        let stalled = self.value == before && (self.value - self.target).abs() < 0.01;
        if stalled || self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Linear,
    /// `cubic-bezier(.3, 0, 0, 1)`, used for the wavy amplitude.
    Out,
    /// Material's emphasized decelerate, `cubic-bezier(.05, .7, .1, 1)`: content arriving.
    Decelerate,
}

impl Ease {
    pub fn apply(self, t: f32) -> f32 {
        match self {
            Ease::Linear => t,
            Ease::Out => cubic_bezier(0.3, 0.0, 0.0, 1.0, t),
            Ease::Decelerate => cubic_bezier(0.05, 0.7, 0.1, 1.0, t),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    start: Instant,
    dur: Duration,
    ease: Ease,
}

impl Tween {
    pub fn new(from: f32, to: f32, start: Instant, dur: Duration, ease: Ease) -> Self {
        let dur = if reduced_motion() {
            Duration::ZERO
        } else {
            dur
        };
        Tween {
            from,
            to,
            start,
            dur,
            ease,
        }
    }

    pub fn at(&self, now: Instant) -> f32 {
        if self.dur.is_zero() {
            return self.to;
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / self.dur.as_secs_f32())
            .clamp(0.0, 1.0);
        self.from + (self.to - self.from) * self.ease.apply(t)
    }

    pub fn is_done(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) >= self.dur
    }
}

#[derive(Clone, Copy, Debug)]
enum Motion {
    Spring(Spring),
    Tween(Tween),
}

/// Animated values keyed by a stable id; `is_active` drives the frame subscription.
#[derive(Default)]
pub struct AnimationClock {
    values: std::collections::HashMap<&'static str, (f32, Motion)>,
    last: Option<Instant>,
}

impl AnimationClock {
    pub fn spring(&mut self, key: &'static str, target: f32, stiffness: f32, damping: f32) {
        let value = self.values.get(key).map_or(target, |(v, _)| *v);
        let mut spring = match self.values.get(key) {
            Some((_, Motion::Spring(s))) => *s,
            _ => Spring::new(value, stiffness, damping),
        };
        spring.set_target(target);
        self.values
            .insert(key, (spring.value, Motion::Spring(spring)));
    }

    /// Jumps a spring to `value` with no motion (the next `spring` call animates from there).
    pub fn reset(&mut self, key: &'static str, value: f32, stiffness: f32, damping: f32) {
        self.values.insert(
            key,
            (
                value,
                Motion::Spring(Spring::new(value, stiffness, damping)),
            ),
        );
    }

    pub fn tween(
        &mut self,
        key: &'static str,
        target: f32,
        now: Instant,
        dur: Duration,
        ease: Ease,
    ) {
        let from = self.get(key).unwrap_or(target);
        self.tween_from(key, from, target, now, dur, ease);
    }

    fn tween_from(
        &mut self,
        key: &'static str,
        from: f32,
        target: f32,
        now: Instant,
        dur: Duration,
        ease: Ease,
    ) {
        if self
            .values
            .get(key)
            .is_some_and(|(_, m)| matches!(m, Motion::Tween(t) if t.to == target))
        {
            return;
        }
        let tween = Tween::new(from, target, now, dur, ease);
        self.values.insert(key, (from, Motion::Tween(tween)));
    }

    /// Eases a show/hide value toward 1 (open) or 0 (closed) over `OVERLAY_MS`.
    /// Absent keys read as 0 (see `value`), so an overlay that opens for the first time
    /// fades and slides in from nothing. Closing a key that never opened does nothing.
    pub fn presence(&mut self, key: &'static str, open: bool, now: Instant) {
        if !open && self.get(key).is_none() {
            return;
        }
        let target = if open { 1.0 } else { 0.0 };
        let from = self.value(key, 0.0);
        self.tween_from(
            key,
            from,
            target,
            now,
            Duration::from_millis(OVERLAY_MS),
            Ease::Out,
        );
    }

    pub fn get(&self, key: &str) -> Option<f32> {
        self.values.get(key).map(|(v, _)| *v)
    }

    pub fn value(&self, key: &str, default: f32) -> f32 {
        self.get(key).unwrap_or(default)
    }

    pub fn tick(&mut self, now: Instant) {
        let dt = self
            .last
            .map_or(Duration::ZERO, |l| now.saturating_duration_since(l));
        self.last = Some(now);
        for (value, motion) in self.values.values_mut() {
            match motion {
                Motion::Spring(s) => {
                    s.step(dt);
                    *value = s.value;
                }
                Motion::Tween(t) => *value = t.at(now),
            }
        }
    }

    pub fn is_spring_active(&self, key: &str) -> bool {
        matches!(self.values.get(key), Some((_, Motion::Spring(s))) if !s.is_settled())
    }

    pub fn is_active(&self, now: Instant) -> bool {
        self.values.values().any(|(_, m)| match m {
            Motion::Spring(s) => !s.is_settled(),
            Motion::Tween(t) => !t.is_done(now),
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/anim.rs"]
mod tests;
