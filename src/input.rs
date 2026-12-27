//! the Switch's buttons, sticks and touch screen as the 3DS's, plain logic so it can be tested anywhere

/// the bits libnx reports (HidNpadButton)
pub mod nx {
    pub const A: u64 = 1 << 0;
    pub const B: u64 = 1 << 1;
    pub const X: u64 = 1 << 2;
    pub const Y: u64 = 1 << 3;
    pub const STICK_L: u64 = 1 << 4;
    pub const STICK_R: u64 = 1 << 5;
    pub const L: u64 = 1 << 6;
    pub const R: u64 = 1 << 7;
    pub const ZL: u64 = 1 << 8;
    pub const ZR: u64 = 1 << 9;
    pub const PLUS: u64 = 1 << 10;
    pub const MINUS: u64 = 1 << 11;
    pub const LEFT: u64 = 1 << 12;
    pub const UP: u64 = 1 << 13;
    pub const RIGHT: u64 = 1 << 14;
    pub const DOWN: u64 = 1 << 15;
}

/// Switch button to 3DS button (the bits zakuro's PadState uses), the face buttons sit in the same places
/// (− is the port's own: as SELECT it brought up the title's question to save, which + does as START)
const BUTTONS: [(u64, u32); 13] = [
    (nx::A, 1 << 0),
    (nx::B, 1 << 1),
    (nx::PLUS, 1 << 3),
    (nx::RIGHT, 1 << 4),
    (nx::LEFT, 1 << 5),
    (nx::UP, 1 << 6),
    (nx::DOWN, 1 << 7),
    (nx::R, 1 << 8),
    (nx::L, 1 << 9),
    (nx::X, 1 << 10),
    (nx::Y, 1 << 11),
    (nx::ZL, 1 << 14),
    (nx::ZR, 1 << 15),
];

pub fn buttons(held: u64) -> u32 {
    BUTTONS.iter().filter(|(from, _)| held & from != 0).fold(0, |all, (_, to)| all | to)
}

/// a stick axis as -1.0 to 1.0, small drift being nothing
pub fn stick(x: i32, y: i32) -> (f32, f32) {
    let (x, y) = (x as f32 / 32767.0, y as f32 / 32767.0);
    match x.hypot(y) < 0.12 {
        true => (0.0, 0.0),
        false => (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)),
    }
}

/// where the bottom screen is on the 1280x720 touch panel (left, top, width, height), none when hidden
pub fn bottom_screen(layout: u32) -> Option<(i32, i32, i32, i32)> {
    match layout {
        0 => Some((952, 472, 320, 240)),
        1 => None,
        _ => Some((160, 0, 960, 720)),
    }
}

/// a finger at (x, y) as a pixel of the 320x240 touch screen
/// one starting outside the screen's picture does nothing, one dragged out of it stays at its edge
pub fn touch(finger: Option<(i32, i32)>, layout: u32, dragging: bool) -> Option<(u16, u16)> {
    let ((x, y), (left, top, width, height)) = (finger?, bottom_screen(layout)?);
    let inside = (left..left + width).contains(&x) && (top..top + height).contains(&y);
    (inside || dragging).then(|| {
        let across = ((x - left) * 320 / width).clamp(0, 319);
        let down = ((y - top) * 240 / height).clamp(0, 239);
        (across as u16, down as u16)
    })
}

/// keeps what was pressed for at least two frames: the title reads input every other one
#[derive(Default)]
pub struct Latch {
    pressed: u32,
    fresh: u32,
    touch: Option<(u16, u16)>,
    touched: u32,
}

impl Latch {
    pub fn buttons(&mut self, now: u32) -> u32 {
        let out = now | self.fresh;
        self.fresh = now & !self.pressed;
        self.pressed = now;
        out
    }

    pub fn touch(&mut self, now: Option<(u16, u16)>) -> Option<(u16, u16)> {
        match now {
            Some(at) => {
                self.touched += 1;
                self.touch = Some(at);
                Some(at)
            }
            None => {
                let held = (self.touched == 1).then_some(self.touch).flatten();
                self.touched = 0;
                held
            }
        }
    }

    pub fn dragging(&self) -> bool {
        self.touched > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_land_where_the_3ds_has_them() {
        assert_eq!(buttons(nx::A | nx::PLUS | nx::MINUS | nx::UP), 1 | 1 << 3 | 1 << 6);
        assert_eq!(buttons(nx::STICK_L | nx::STICK_R), 0);
    }

    #[test]
    fn the_corners_of_each_layout_are_the_screens_corners() {
        assert_eq!(touch(Some((952, 472)), 0, false), Some((0, 0)));
        assert_eq!(touch(Some((1271, 711)), 0, false), Some((319, 239)));
        assert_eq!(touch(Some((160, 0)), 2, false), Some((0, 0)));
        assert_eq!(touch(Some((1119, 719)), 2, false), Some((319, 239)));
        assert_eq!(touch(Some((640, 360)), 2, false), Some((160, 120)));
    }

    #[test]
    fn outside_does_nothing_unless_dragged_there() {
        assert_eq!(touch(Some((100, 100)), 0, false), None);
        assert_eq!(touch(Some((100, 100)), 0, true), Some((0, 0)));
        assert_eq!(touch(Some((1000, 500)), 1, false), None);
        assert_eq!(touch(None, 0, true), None);
    }

    #[test]
    fn a_tap_one_frame_long_lasts_two() {
        let mut latch = Latch::default();
        assert_eq!(latch.buttons(1), 1);
        assert_eq!(latch.buttons(0), 1);
        assert_eq!(latch.buttons(0), 0);
        assert_eq!(latch.buttons(1), 1);
        assert_eq!(latch.buttons(1), 1);
        assert_eq!(latch.buttons(0), 0);
        assert_eq!(latch.touch(Some((3, 4))), Some((3, 4)));
        assert_eq!(latch.touch(None), Some((3, 4)));
        assert_eq!(latch.touch(None), None);
    }

    #[test]
    fn a_resting_stick_is_still() {
        assert_eq!(stick(1000, -1500), (0.0, 0.0));
        assert_eq!(stick(32767, 0), (1.0, 0.0));
    }
}
