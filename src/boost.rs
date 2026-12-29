//! in handheld mode the GPU's speed goes one or two of the system's own up while a scene is too much for the one picked, and
//! back once it isn't: a picture that takes longer than the two refreshes it has is one the player sees missing
use crate::modes::MODES;

/// ms a picture may take b4 it's nearly late, and what it'd have to take at the speed below to go back there
const HEAVY: f64 = 29.5;
const LIGHT: f64 = 25.5;
/// frames between two looks, and how many of those it has to be light for
const LOOK: u32 = 10;
const CALM: u32 = 30;
/// a speed that turns out to be needed right after it was left is kept for longer
const SOON: u32 = 60;
const MOST_CALM: u32 = 240;

pub struct Boost {
    /// what's in use, one of MODES
    pub now: usize,
    picked: usize,
    frames: u32,
    calm: u32,
    needs: u32,
    /// looks since it went down
    since: u32,
    /// how often it went up since it was last told
    ups: u32,
}

impl Boost {
    pub fn new(picked: usize) -> Boost {
        Boost { now: picked, picked, frames: 0, calm: 0, needs: CALM, since: SOON, ups: 0 }
    }

    /// each frame: `longest` tells the longest picture since it was last asked, 0 for none. The speed to go to, when it's
    /// another. `free`: there's one to pick, not on the dock
    pub fn step(&mut self, picked: usize, free: bool, longest: impl FnOnce() -> f64) -> Option<usize> {
        if picked != self.picked || !free {
            *self = Boost { ups: self.ups, ..Boost::new(picked) };
            return None;
        }
        self.frames += 1;
        if self.frames % LOOK != 0 {
            return None;
        }
        let took = longest();
        self.since = self.since.saturating_add(1);
        if took > HEAVY {
            self.calm = 0;
            // loading isn't a scene
            if self.now + 1 < MODES.len() && took < 200.0 {
                self.needs = if self.since < SOON { (self.needs * 2).min(MOST_CALM) } else { CALM };
                self.now += 1;
                self.ups += 1;
                return Some(self.now);
            }
            return None;
        }
        if self.now == picked {
            return None;
        }
        let below = took * f64::from(MODES[self.now].mhz) / f64::from(MODES[self.now - 1].mhz);
        self.calm = if below < LIGHT { self.calm + 1 } else { 0 };
        if self.calm < self.needs {
            return None;
        }
        (self.calm, self.since) = (0, 0);
        self.now -= 1;
        Some(self.now)
    }

    /// how often it went up since this was asked
    pub fn told(&mut self) -> u32 {
        std::mem::take(&mut self.ups)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// so many looks at a scene that takes `ms` at the lowest speed: where it is after each
    fn looks(boost: &mut Boost, picked: usize, ms: f64, count: u32) -> Vec<usize> {
        (0..count).map(|_| { (0..LOOK).for_each(|_| { let now = boost.now; boost.step(picked, true, || ms * 307.0 / f64::from(MODES[now].mhz)); }); boost.now }).collect()
    }

    #[test]
    fn a_heavy_scene_has_it_faster_and_a_light_one_as_it_was() {
        let mut boost = Boost::new(0);
        assert!(looks(&mut boost, 0, 24.0, 50).iter().all(|&now| now == 0));
        assert_eq!(looks(&mut boost, 0, 35.0, 3), [1, 1, 1]);
        assert_eq!(looks(&mut boost, 0, 42.0, 100).last(), Some(&2));
        assert_eq!(looks(&mut boost, 0, 20.0, CALM * 2 + 2).last(), Some(&0));
        assert_eq!(boost.told(), 2);
    }

    #[test]
    fn one_right_at_the_edge_doesnt_have_it_go_up_and_down_all_the_time() {
        let mut boost = Boost::new(0);
        // heavy for a look now and then, light else
        for _ in 0..40 {
            looks(&mut boost, 0, 32.0, 1);
            looks(&mut boost, 0, 24.0, 40);
        }
        assert!(boost.told() < 15);
    }

    #[test]
    fn whats_picked_is_the_least_and_the_docks_is_the_systems() {
        let mut boost = Boost::new(2);
        assert!(looks(&mut boost, 2, 90.0, 20).iter().all(|&now| now == 2));
        assert!((0..100).all(|_| boost.step(1, false, || 60.0).is_none()) && boost.now == 1);
        assert_eq!(looks(&mut boost, 1, 50.0, 1), [2]);
        // loading
        let mut boost = Boost::new(0);
        assert!((0..100).all(|_| boost.step(0, true, || 290.0).is_none()));
    }
}
