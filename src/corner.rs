//! when the second screen goes small into the corner: only once it held something for a while, or what passes over it
//! between a dialog's screens would flash there

use std::time::{Duration, Instant};

/// about a second
const STEADY: u32 = 60;
/// how long the right stick is kept in for the large map
const LONG: Duration = Duration::from_secs(1);

/// how the second screen goes over the top one
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum View {
    #[default]
    Small,
    Off,
    Large,
}

/// the right stick pressed in: a click puts the small one away or back, kept in for a second it goes large
#[derive(Default)]
pub struct Stick {
    pub view: View,
    since: Option<Instant>,
    /// this press did something already, or it's for something else
    spent: bool,
}

impl Stick {
    /// `other` is the left one, both together are a picture of the screens. Whether the view changed
    pub fn step(&mut self, held: bool, other: bool, now: Instant) -> bool {
        let was = self.view;
        if held {
            let since = *self.since.get_or_insert(now);
            self.spent |= other;
            if !self.spent && now.duration_since(since) >= LONG {
                self.spent = true;
                self.view = if was == View::Large { View::Small } else { View::Large };
            }
        } else if self.since.take().is_some() && !std::mem::take(&mut self.spent) {
            self.view = if was == View::Small { View::Off } else { View::Small };
        }
        self.view != was
    }
}

#[derive(Default)]
pub struct Corner {
    /// frames in a row it had something to show
    steady: u32,
}

impl Corner {
    pub fn shown(&self) -> bool {
        self.steady >= STEADY
    }

    /// another kind of screen came up, it starts over
    pub fn turn(&mut self) {
        self.steady = 0;
    }

    /// the player asked for it
    pub fn force(&mut self) {
        self.steady = STEADY;
    }

    /// `nothing` to show there as of the last look, `pressed` a button went down: what it sets off passes over the screen
    pub fn step(&mut self, nothing: bool, pressed: bool) {
        self.steady = match nothing || pressed && !self.shown() {
            true => 0,
            false => self.steady.saturating_add(1),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the view after each press of so many milliseconds
    fn presses(stick: &mut Stick, presses: &[(u64, bool)]) -> Vec<View> {
        let mut now = Instant::now();
        presses.iter().map(|&(long, other)| {
            for _ in 0..=long / 16 {
                stick.step(true, other, now);
                now += Duration::from_millis(16);
            }
            stick.step(false, false, now);
            now += Duration::from_millis(100);
            stick.view
        }).collect()
    }

    #[test]
    fn clicks_only_turn_it_on_and_off() {
        use View::*;
        assert_eq!(presses(&mut Stick::default(), &[(80, false); 6]), [Off, Small, Off, Small, Off, Small]);
        assert_eq!(presses(&mut Stick::default(), &[(900, false); 2]), [Off, Small]);
    }

    #[test]
    fn a_second_makes_it_large_and_a_click_small_again() {
        use View::*;
        assert_eq!(presses(&mut Stick::default(), &[(1100, false), (80, false), (3000, false), (1100, false), (80, false), (1100, false)]), [Large, Small, Large, Small, Off, Large]);
        // while it's still kept in
        let (mut stick, now) = (Stick::default(), Instant::now());
        assert!(!stick.step(true, false, now) && !stick.step(true, false, now + Duration::from_millis(990)));
        assert!(stick.step(true, false, now + LONG) && stick.view == Large);
        assert!(!stick.step(true, false, now + LONG * 3) && !stick.step(false, false, now + LONG * 3));
    }

    #[test]
    fn both_sticks_leave_it_as_it_is() {
        assert_eq!(presses(&mut Stick::default(), &[(80, true), (2000, true), (80, false)]), [View::Small, View::Small, View::Off]);
    }
}
