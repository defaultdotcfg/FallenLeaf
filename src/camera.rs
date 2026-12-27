//! other cameras outdoors: the GameCube title's, from high up, no sky, straight down on where one walks, and one that
//! goes all around who walks, w/ the right stick. The title works its camera out anew each frame from a table of places
//! it can be at (and takes up on the left stick for away from it, whichever way it looks), so what's changed is a line of that table

/// the line for walking outdoors: an offset from who walks, the distance, and two angles, 65536 all around: down and about
const OUTDOORS: u32 = 0x0095_1C34;
/// the line for the low one Up has, which stays: what tells that it's this title's table
const LOW: u32 = 0x0095_1CE8;
type Line = ([f32; 4], [u16; 2]);
const TITLES: Line = ([0.0, 0.0, 32.0, 300.0], [0x2888, 0]);
const TITLES_LOW: Line = ([0.0, 30.0, 16.0, 300.0], [0x1B05, 0]);
const CLASSIC: Line = ([0.0, 0.0, -8.0, 380.0], [0x31C7, 0]);
/// around the middle of who walks
const FREE: Line = ([0.0, 4.0, 0.0, 230.0], [0x1555, 0]);
/// how far down it may look, 10 to 75 degrees, and how close it comes: high up it's further away
const DOWN: (f32, f32) = (1820.0, 13653.0);
const FAR: (f32, f32) = (190.0, 330.0);
/// all the way around in about two seconds
const SPEED: f32 = 65536.0 / 120.0;
/// frames it takes from one to the other
const WAY: u32 = 24;
/// how long Up is held for it, a shorter press is the title's own Up
const HELD: u32 = 24;

fn bytes((place, angles): Line) -> [u8; 20] {
    let mut out = [0; 20];
    for (at, value) in place.iter().enumerate() {
        out[at * 4..][..4].copy_from_slice(&value.to_le_bytes());
    }
    out[16..18].copy_from_slice(&angles[0].to_le_bytes());
    out[18..].copy_from_slice(&angles[1].to_le_bytes());
    out
}

/// what Up does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Up {
    /// what's held goes to the title as it is
    Through,
    /// kept from it for now
    Kept,
    /// let go of early: the title gets it now
    Late,
    /// the other camera
    Turn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Title,
    Classic,
    Free,
}

impl View {
    pub const ALL: [(View, &'static str); 3] = [(View::Title, "original"), (View::Classic, "classica"), (View::Free, "livre")];

    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    pub fn named(name: &str) -> View {
        Self::ALL.iter().find(|(_, own)| *own == name).map_or(View::Title, |(view, _)| *view)
    }

    fn next(self) -> View {
        Self::ALL[(self as usize + 1) % 3].0
    }
}

#[derive(Default)]
pub struct Camera {
    pub view: View,
    /// how far on the way to the one there is, and what it goes from: offsets and distance, then the angles
    on: u32,
    from: [f32; 6],
    now: [f32; 6],
    /// how flat the town is laid out, for the free one: seen from the side its roundness has everything lean
    flat: (f32, f32),
    /// the free one's angles, 65536 all around
    down: f32,
    about: f32,
    held: u32,
    /// frames the title still gets a short press for
    late: u32,
    /// down since b4 it could mean anything here
    stray: bool,
}

impl Camera {
    pub fn new(view: View) -> Camera {
        let mut camera = Camera { view, on: WAY, down: f32::from(FREE.1[0]), ..Default::default() };
        camera.now = camera.wanted();
        camera.flat.1 = f32::from(u8::from(view == View::Free));
        camera
    }

    fn wanted(&self) -> [f32; 6] {
        let flat = |([a, b, c, d], [down, about]): Line| [a, b, c, d, f32::from(down), f32::from(about)];
        match self.view {
            View::Title => flat(TITLES),
            View::Classic => flat(CLASSIC),
            View::Free => {
                let high = (self.down - DOWN.0) / (DOWN.1 - DOWN.0);
                [FREE.0[0], FREE.0[1], FREE.0[2], FAR.0 + (FAR.1 - FAR.0) * high, self.down, self.about]
            }
        }
    }

    pub fn turn(&mut self, view: View) {
        // the shorter way around
        let mut from = self.now;
        from[5] = (from[5] + 32768.0).rem_euclid(65536.0) - 32768.0;
        self.about = if view == View::Free { 0.0 } else { self.about };
        (self.view, self.from, self.on) = (view, from, 0);
        self.flat.0 = self.flat.1;
        if view == View::Free {
            self.down = f32::from(FREE.1[0]);
        }
    }

    /// how flat the town is to be, 0 to 1, and how far the camera is from who walks
    pub fn flat(&self) -> (f32, f32) {
        (self.flat.1, self.now[3])
    }

    /// the right stick, w/ the free one on
    pub fn look(&mut self, (x, y): (f32, f32)) {
        if self.view == View::Free {
            // finer near the middle
            let curve = |v: f32| v * v.abs().sqrt();
            self.about = (self.about + curve(x) * SPEED).rem_euclid(65536.0);
            self.down = (self.down + curve(y) * SPEED * 0.6).clamp(DOWN.0, DOWN.1);
        }
    }

    /// `free`: walking outdoors w/ nothing up that Up picks from
    pub fn up(&mut self, down: bool, free: bool) -> Up {
        if self.late > 0 {
            self.late -= 1;
            return Up::Late;
        }
        if !free && self.held == 0 {
            self.stray = down;
            return Up::Through;
        }
        if self.stray {
            self.stray = down;
            return Up::Through;
        }
        if down {
            self.held += 1;
            if self.held == HELD {
                self.turn(self.view.next());
                return Up::Turn;
            }
            return Up::Kept;
        }
        let short = std::mem::take(&mut self.held);
        if (1..HELD).contains(&short) {
            self.late = 3;
            return Up::Late;
        }
        Up::Through
    }

    /// each frame: the table's line as it should be. A state that's loaded brings the one it was kept w/
    pub fn step(&mut self, read: impl Fn(u32, &mut [u8]), write: impl FnOnce(u32, &[u8])) {
        self.on = (self.on + 1).min(WAY);
        let far = self.on as f32 / WAY as f32;
        let far = far * far * (3.0 - 2.0 * far);
        let to = self.wanted();
        for (n, now) in self.now.iter_mut().enumerate() {
            *now = if self.on == WAY { to[n] } else { self.from[n] + (to[n] - self.from[n]) * far };
        }
        let level = f32::from(u8::from(self.view == View::Free));
        self.flat.1 = if self.on == WAY { level } else { self.flat.0 + (level - self.flat.0) * far };
        let line = |[a, b, c, d, down, about]: [f32; 6]| bytes(([a, b, c, d], [down.round() as u16, about.round().rem_euclid(65536.0) as u16]));
        let mut low = [0; 20];
        read(LOW, &mut low);
        // (a table that's been moved or another title's isn't touched)
        if low != bytes(TITLES_LOW) {
            return;
        }
        let (line, mut now) = (line(self.now), [0; 20]);
        read(OUTDOORS, &mut now);
        if now != line {
            write(OUTDOORS, &line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_short_up_is_the_titles_and_a_long_one_turns() {
        let mut camera = Camera::new(View::Title);
        assert_eq!(camera.up(true, true), Up::Kept);
        assert_eq!((0..5).map(|_| camera.up(false, true)).collect::<Vec<_>>(), [Up::Late, Up::Late, Up::Late, Up::Late, Up::Through]);
        let all: Vec<Up> = (0..60).map(|_| camera.up(true, true)).collect();
        assert_eq!(all.iter().filter(|&&up| up == Up::Turn).count(), 1);
        assert!(camera.view == View::Classic && !all.contains(&Up::Through));
        assert_eq!(camera.up(false, true), Up::Through);
    }

    #[test]
    fn in_a_menu_up_is_the_titles_at_once_and_stays_so_till_let_go() {
        let mut camera = Camera::new(View::Title);
        assert_eq!(camera.up(true, false), Up::Through);
        assert!((0..60).all(|_| camera.up(true, true) == Up::Through));
        assert_eq!(camera.up(false, true), Up::Through);
        assert_eq!(camera.up(true, true), Up::Kept);
    }

    fn at(line: u32) -> usize {
        [OUTDOORS, LOW].iter().position(|&own| own == line).unwrap()
    }

    #[test]
    fn the_lines_go_there_and_back_to_the_very_bytes() {
        let own = [bytes(TITLES), bytes(TITLES_LOW)];
        let memory = RefCell::new(own);
        let mut camera = Camera::new(View::Title);
        let run = |camera: &mut Camera| {
            for _ in 0..40 {
                camera.step(|line, out| out.copy_from_slice(&memory.borrow()[at(line)]), |line, new| memory.borrow_mut()[at(line)].copy_from_slice(new));
            }
            *memory.borrow()
        };
        assert_eq!(run(&mut camera), own);
        camera.turn(View::Classic);
        assert_eq!(run(&mut camera), [bytes(CLASSIC), own[1]]);
        camera.turn(View::Free);
        for _ in 0..30 {
            camera.look((1.0, -1.0));
        }
        let free = run(&mut camera);
        assert!(free[0][18..] == [0, 0x40] && free[1] == own[1], "{free:x?}");
        assert_eq!(camera.flat().0, 1.0);
        camera.turn(View::Title);
        assert_eq!(run(&mut camera), own);
        assert_eq!(camera.flat(), (0.0, 300.0));
    }

    #[test]
    fn another_table_isnt_touched() {
        let mut camera = Camera::new(View::Free);
        camera.step(|_, out| out.fill(7), |_, _| panic!("written"));
    }
}
