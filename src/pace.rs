//! the console's sixty frames a second, as an average: the title draws every other frame, so a long one is made up
//! for by the short one after it
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_micros(16_667);
/// more than this behind isn't made up for, it'd run fast for a while
const LATE: Duration = Duration::from_millis(50);

pub struct Pace {
    due: Instant,
}

impl Pace {
    pub fn new(now: Instant) -> Pace {
        Pace { due: now }
    }

    /// how long to wait at the end of a frame
    pub fn wait(&mut self, now: Instant) -> Duration {
        self.due += FRAME;
        if now.saturating_duration_since(self.due) > LATE {
            self.due = now;
        }
        self.due.saturating_duration_since(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(frames: &[u64], times: u32) -> f64 {
        let start = Instant::now();
        let (mut now, mut pace) = (start, Pace::new(start));
        for i in 0..times {
            now += Duration::from_micros(frames[i as usize % frames.len()]);
            now += pace.wait(now);
        }
        times as f64 / (now - start).as_secs_f64()
    }

    #[test]
    fn short_frames_make_up_for_long_ones() {
        assert!((run(&[25_000, 5_000], 600) - 60.0).abs() < 0.2);
        // never faster than the console, and no rush after a long stop
        assert!(run(&[2_000], 600) < 60.1);
        assert!(run(&[20_000], 600) < 50.1);
        let mut stop = vec![5_000; 600];
        stop[0] = 5_000_000;
        assert!((run(&stop, 600) - 600.0 / (5.0 + 599.0 / 60.0)).abs() < 0.5);
    }
}
