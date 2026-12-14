//! Animation values advance on reads, including reads made while drawing.
use std::cell::Cell;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "animation")]
mod ffi {
    extern "Rust" {
        fn advance(value: f64, target: f64, rate: f64, duration: f64) -> f64;
    }

    // SAFETY: the desktop clock is a noexcept scalar read. The replay driver
    // installs its clock before constructing the engine and runs single-threaded.
    unsafe extern "C++" {
        include!("chrono.hh");
        #[namespace = "animclock"]
        #[allow(dead_code)]
        fn ticks() -> i64;
    }
}

pub fn advance(value: f64, target: f64, rate: f64, duration: f64) -> f64 {
    let diff = value - target;
    let adjustment = (rate * duration.clamp(0.0, 1.0)).min(diff.abs());
    if diff > 0.0 {
        value - adjustment
    } else {
        value + adjustment
    }
}

// IEEE remainder uses the nearest even quotient, including at a half turn.
pub(crate) fn remainder(delta: f64, period: f64) -> f64 {
    let reduced = delta % (period * 2.0);
    reduced - period * (reduced / period).round_ties_even()
}

pub fn ease(
    position: &mut f64,
    velocity: &mut f64,
    target: f64,
    left: f64,
    songs: u32,
    right: f64,
    duration: f64,
) {
    if duration.is_nan() || duration <= 0.0 {
        return;
    }
    if duration > 1.0 {
        *velocity = 0.0;
        *position = target;
        return;
    }
    let width = left + f64::from(songs);
    let period = width + right;
    let rounds = (1.0 + 1000.0 * duration) as u32;
    let dt = duration / f64::from(rounds);
    for _ in 0..rounds {
        let d = remainder(target - *position, period);
        if velocity.abs() <= 0.1 && d.abs() <= 0.01 {
            *velocity = 0.0;
            *position = target;
            break;
        }
        let mut acceleration = if d > 0.0 { 50.0 } else { -50.0 };
        if d * *velocity > 0.0 && velocity.abs() > 2.0 * 0.95 * 50.0 * d / *velocity {
            acceleration = -acceleration;
        }
        *velocity += dt * acceleration;
        *position += dt * *velocity;
    }
    *position %= period;
    if *position < 0.0 {
        *position += period;
    }
    if *position > width {
        *position -= period;
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static WALL: Cell<i64> = const { Cell::new(0) };
}

fn ticks() -> i64 {
    #[cfg(test)]
    {
        WALL.get()
    }
    #[cfg(not(test))]
    {
        ffi::ticks()
    }
}

#[derive(Clone)]
pub(crate) struct Animation {
    pub value: Cell<f64>,
    pub target: f64,
    rate: f64,
    last: Cell<i64>,
}

impl Animation {
    pub fn new(value: f64, rate: f64) -> Self {
        Self {
            value: Cell::new(value),
            target: value,
            rate,
            last: Cell::new(ticks()),
        }
    }

    /// Counts elapsed seconds with the same one-second cap per read as AnimValue.
    pub fn timer() -> Self {
        let mut clock = Self::new(0.0, 1.0);
        clock.target = f64::INFINITY;
        clock
    }

    pub fn set_rate(&mut self, rate: f64) {
        self.rate = rate;
    }

    pub fn step(&mut self, value: f64) {
        self.target = value;
        self.value.set(value);
    }

    pub fn get(&self) -> f64 {
        let now = ticks();
        let elapsed = now.saturating_sub(self.last.replace(now)) as f64 / 1e9;
        let next = advance(self.value.get(), self.target, self.rate, elapsed);
        self.value.set(next);
        next
    }
}
