// CSS-style animation: cubic-bezier() and transitions between values
use std::time::Instant;

#[derive(Clone, Copy)]
pub struct Bezier(pub f32, pub f32, pub f32, pub f32);

// curves from highlight-renderer.css
pub const OUT: Bezier = Bezier(0.2, 0.8, 0.2, 1.0); // hm-in
pub const INK: Bezier = Bezier(0.65, 0.0, 0.25, 1.0); // .tabs__ink
pub const POP: Bezier = Bezier(0.2, 0.8, 0.2, 1.4); // hm-pop, with overshoot
pub const EASE: Bezier = Bezier(0.25, 0.1, 0.25, 1.0); // ease

impl Bezier {
    fn axis(a: f32, b: f32, t: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    }
    pub fn at(self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.0 || x >= 1.0 {
            return x;
        }
        // solve x(t) = x with Newton, then bisection just in case
        let mut t = x;
        for _ in 0..8 {
            let err = Self::axis(self.0, self.2, t) - x;
            let d = {
                let u = 1.0 - t;
                3.0 * u * u * self.0 + 6.0 * u * t * (self.2 - self.0) + 3.0 * t * t * (1.0 - self.2)
            };
            if err.abs() < 1e-5 || d.abs() < 1e-6 {
                break;
            }
            t = (t - err / d).clamp(0.0, 1.0);
        }
        Self::axis(self.1, self.3, t)
    }
}

pub fn secs(from: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(from).as_secs_f32()
}

/// Animation progress 0..1 with delay and duration (seconds) on a curve
pub fn progress(start: Instant, now: Instant, delay: f32, dur: f32, curve: Bezier) -> f32 {
    curve.at(((secs(start, now) - delay) / dur).clamp(0.0, 1.0))
}

#[derive(Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    at: Instant,
    dur: f32,
    curve: Bezier,
}

impl Tween {
    pub fn new(v: f32, dur: f32, curve: Bezier) -> Self {
        Self { from: v, to: v, at: Instant::now(), dur, curve }
    }
    pub fn value(&self, now: Instant) -> f32 {
        let t = (secs(self.at, now) / self.dur).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * self.curve.at(t)
    }
    pub fn go(&mut self, to: f32, now: Instant) {
        if (self.to - to).abs() < f32::EPSILON {
            return;
        }
        self.from = self.value(now);
        self.to = to;
        self.at = now;
    }
    pub fn busy(&self, now: Instant) -> bool {
        secs(self.at, now) < self.dur
    }
}
