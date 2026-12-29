//! the title's clock after the console's. It takes the time once and counts its own ticks from there, so a time set by hand,
//! another time zone or a while asleep went unseen till the next start

/// apart by less than this the title's left alone, its own pace wanders a little
const APART: i64 = 30_000;

/// how far the console's clock was from the title's when they were last known to agree
#[derive(Default)]
pub struct Clock(Option<i64>);

impl Clock {
    /// both in millis; the time the title is to have when the console's has jumped
    pub fn step(&mut self, console: i64, title: u64) -> Option<u64> {
        let now = console - title as i64;
        let moved = now - *self.0.get_or_insert(now);
        (moved.abs() >= APART).then(|| (title as i64 + moved).max(0) as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_jumps_and_nothing_else() {
        let mut clock = Clock::default();
        assert_eq!(clock.step(5_000_000, 1_000_000), None);
        assert_eq!(clock.step(5_029_000, 1_000_000), None);
        // three hours on, then back a day
        assert_eq!(clock.step(5_001_000 + 10_800_000, 1_001_000), Some(1_001_000 + 10_800_000));
        assert_eq!(clock.step(5_002_000 + 10_800_000, 1_002_000 + 10_800_000), None);
        assert_eq!(clock.step(105_002_000 - 86_400_000, 101_002_000), Some(101_002_000 - 86_400_000));
    }
}
