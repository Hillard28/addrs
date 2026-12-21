//! The timing loop both sides use, so their numbers compare.
//!
//! A call is repeated in batches. The batch size doubles until one batch
//! takes at least [`Timing::batch`] (this also warms caches), then
//! [`Timing::rounds`] batches are timed and the median time per call is
//! kept. One thread, no other work in between.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// How long to time each call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timing {
    /// The shortest batch, in microseconds.
    pub batch_micros: u64,
    /// Batches timed after calibration; the median is kept.
    pub rounds: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            batch_micros: 5_000,
            rounds: 21,
        }
    }
}

/// Most calls in one batch, so a call the optimizer reduced to nothing
/// cannot loop forever.
const MAX_ITERS: u64 = 1 << 30;

/// The median time of one call of `f`, in nanoseconds.
pub fn per_call_nanos(timing: Timing, mut f: impl FnMut()) -> f64 {
    let batch = Duration::from_micros(timing.batch_micros);
    let mut iters: u64 = 1;
    loop {
        let elapsed = run_batch(iters, &mut f);
        if elapsed >= batch || iters >= MAX_ITERS {
            break;
        }
        iters = iters.saturating_mul(2).min(MAX_ITERS);
    }
    let mut per_call: Vec<f64> = (0..timing.rounds.max(1))
        .map(|_| run_batch(iters, &mut f).as_nanos() as f64 / iters as f64)
        .collect();
    per_call.sort_by(f64::total_cmp);
    per_call[per_call.len() / 2]
}

fn run_batch(iters: u64, f: &mut impl FnMut()) -> Duration {
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    start.elapsed()
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;

    use super::*;

    #[test]
    fn times_a_sleep_roughly() {
        let timing = Timing {
            batch_micros: 1_000,
            rounds: 3,
        };
        let nanos = per_call_nanos(timing, || std::thread::sleep(Duration::from_micros(200)));
        assert!(nanos >= 200_000.0, "{nanos}");
    }

    #[test]
    fn a_trivial_call_ends() {
        let timing = Timing {
            batch_micros: 10,
            rounds: 1,
        };
        let nanos = per_call_nanos(timing, || {
            black_box(1 + 1);
        });
        assert!(nanos.is_finite() && nanos >= 0.0);
    }
}
