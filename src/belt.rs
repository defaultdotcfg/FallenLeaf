//! the belt under the open pockets: what left and right take, w/ the title's own pictures. A gives one back to the pockets
//! or puts one of theirs there, Y throws it away

use std::collections::HashMap;
use std::io::Read;

use crate::board::Target;
use crate::canvas::{Canvas, Side};
use crate::items::{Items, PICTURE};
use crate::pockets::{belongs, Belt, EMPTY, KINDS};

/// the strip on the window's page, right under the board
pub const PLACE: [i32; 4] = [256, 651, 768, 64];
/// its places in the bottom screen's pixels, that goes on under the screen's end
const ROW: i32 = 244;
const SIDE: i32 = 21;

fn cell(n: usize) -> [i32; 4] {
    [34 + 23 * n as i32, ROW, SIDE, SIDE]
}

/// what the outline goes to. A tap there is no tap on the screen
pub fn targets() -> [Target; KINDS] {
    std::array::from_fn(|n| {
        let from = cell(n);
        Target { from, radius: 5, tap: ((from[0] + SIDE / 2) as u16, (ROW + SIDE / 2) as u16), steps: None, to: None, grab: None }
    })
}

/// a finger on the window, on which of its places
pub fn touched((x, y): (i32, i32)) -> Option<usize> {
    (0..KINDS).find(|&n| {
        let [left, top, side] = spot(cell(n));
        (left..left + side).contains(&(x - PLACE[0])) && (top..top + side).contains(&(y - PLACE[1]))
    })
}

/// left, top and side of one on the strip
fn spot([x, y, side, _]: [i32; 4]) -> [i32; 3] {
    [640 + (x - 160) * 12 / 5 - PLACE[0], 72 + (y * 12 + 2) / 5 - PLACE[1], (side * 12 + 2) / 5]
}

pub type Pictures = HashMap<u16, Vec<u8>>;

/// the title's pictures of all that goes in hand. They're looked for in its files once and kept beside the port
pub fn pictures(update: &str, kept: &str) -> Pictures {
    const ONE: usize = 2 + PICTURE * PICTURE * 4;
    let mut bytes = Vec::new();
    if std::fs::File::open(kept).and_then(|mut file| file.read_to_end(&mut bytes)).is_ok() && !bytes.is_empty() && bytes.len() % ONE == 0 {
        return bytes.chunks_exact(ONE).map(|one| (u16::from_le_bytes([one[0], one[1]]), one[2..].to_vec())).collect();
    }
    let Ok(items) = Items::read(std::path::Path::new(update)) else { return Pictures::new() };
    let all: Pictures = (0x2000..0x4000u16).filter(|&item| belongs(item.into())).filter_map(|item| Some((item, items.picture(item.into())?.to_vec()))).collect();
    let bytes: Vec<u8> = all.iter().flat_map(|(item, picture)| item.to_le_bytes().into_iter().chain(picture.iter().copied())).collect();
    let new = format!("{kept}.novo");
    if std::fs::write(&new, bytes).is_ok() {
        let _ = std::fs::remove_file(kept);
        let _ = std::fs::rename(new, kept);
    }
    all
}

/// the strip as it's to be laid over the window: what's in hand, the belt and two lines
pub fn draw(canvas: &mut Canvas, pictures: &Pictures, belt: &Belt, hand: u32, lines: [&str; 2]) -> (Vec<u8>, i32, i32) {
    const CLOTH: u32 = 0x2E8B3D;
    const HOLE: u32 = 0x1F6E2D;
    const LIGHT: u32 = 0xA9EDE8;
    let page = [0, 0, PLACE[2], PLACE[3]];
    canvas.fill(page, 0, CLOTH, 255);
    let cells = [[5, ROW, SIDE, SIDE]].into_iter().chain((0..KINDS).map(cell));
    for (n, (from, &item)) in cells.zip([&hand].into_iter().chain(belt)).enumerate() {
        let [left, top, side] = spot(from);
        let full = item != EMPTY;
        canvas.fill([left, top, side, side], if n == 0 { side / 2 } else { 12 }, if full && belongs(item) { LIGHT } else { HOLE }, 255);
        // a full closet has something else there
        if full && !belongs(item) {
            canvas.text("–", left + side / 2, top + side / 2, 24, CLOTH, Side::Middle);
        } else if let Some(picture) = pictures.get(&(item as u16)) {
            canvas.cutout(picture, PICTURE as i32, [left + 4, top + 4, side - 8, side - 8]);
        } else if full {
            canvas.fill([left + 17, top + 17, side - 34, side - 34], 8, CLOTH, 255);
        }
    }
    let left = spot(cell(KINDS))[0] + 6;
    for (line, y, size) in [(lines[0], 21, 20), (lines[1], 45, 18)] {
        let line = canvas.fitted(line, size, PLACE[2] - left - 14);
        canvas.text(&line, left, y, size, 0xFFFBE8, Side::Left);
    }
    canvas.cut(page, 18, 255)
}

/// the title only looks at the pockets as it opens them: closed and opened again w/ the last picture left up meanwhile
#[derive(Default)]
pub struct Again {
    step: Step,
    /// frames in this step, and in all
    ran: u32,
    all: u32,
    /// what the last picture had
    walks: bool,
    pockets: bool,
    /// for how long it's had that
    same: u32,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Step {
    #[default]
    No,
    Closing,
    Opening,
}

/// what's to be pressed for it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Nothing,
    B,
    X,
}

impl Again {
    /// how long a button is held, and how long till it's pressed once more when nothing came of it
    const PRESS: u32 = 6;
    const ONCE_MORE: u32 = 30;
    /// closed for that long it's closed (the board is taken for none for a moment as it slides), open for that long it's still
    const CLOSED: u32 = 10;
    const STILL: u32 = 20;
    const MOST: u32 = 400;

    pub fn start(&mut self) {
        *self = Again { step: Step::Closing, pockets: true, ..Again::default() };
    }

    pub fn on(&self) -> bool {
        self.step != Step::No
    }

    /// a new picture of the second screen, by what's on it
    pub fn look(&mut self, walks: bool, pockets: bool) {
        let now = (walks && !pockets, pockets);
        if now != (self.walks, self.pockets) {
            ((self.walks, self.pockets), self.same) = (now, 0);
        }
    }

    /// each frame while it's on
    pub fn step(&mut self) -> Press {
        self.ran += 1;
        self.all += 1;
        self.same += 1;
        match self.step {
            Step::Closing if self.walks && self.same > Self::CLOSED => (self.step, self.ran) = (Step::Opening, 1),
            Step::Opening if self.pockets && self.same > Self::STILL => self.step = Step::No,
            _ => {}
        }
        if self.all > Self::MOST {
            self.step = Step::No;
        }
        let (press, wanted) = match self.step {
            Step::No => return Press::Nothing,
            Step::Closing => (Press::B, self.pockets),
            Step::Opening => (Press::X, self.walks),
        };
        if self.ran > Self::ONCE_MORE && wanted {
            self.ran = 1;
        }
        if self.ran <= Self::PRESS { press } else { Press::Nothing }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_and_opened_again() {
        let mut again = Again::default();
        assert!(!again.on());
        // the first X is missed. As it closes and as it opens it's taken for something else for a moment
        again.start();
        let mut presses = Vec::new();
        let mut opens = None;
        for n in 0..300u32 {
            let press = again.step();
            if n > 60 && press == Press::X && opens.is_none() {
                opens = Some(n);
            }
            presses.push(press);
            let open = n < 20 || opens.is_some_and(|at| n > at + 10);
            again.look(n == 3 || !open && opens.is_none_or(|at| n < at + 3), open && n != 3);
        }
        assert!(!again.on());
        let last = presses.iter().rposition(|&press| press != Press::Nothing).unwrap();
        assert!(presses[..6] == [Press::B; 6] && presses[last] == Press::X && last < 80, "{presses:?}");
        assert!(presses.iter().filter(|&&press| press == Press::X).count() <= 18);
        // never for ever
        again.start();
        assert!((0..500).any(|_| { again.step(); !again.on() }));
    }

    #[test]
    fn its_places_are_under_the_screen_and_a_finger_finds_them() {
        for (n, target) in targets().iter().enumerate() {
            assert!(target.tap.1 >= 240);
            let [left, top, side] = spot(target.from);
            assert_eq!(touched((PLACE[0] + left + side / 2, PLACE[1] + top + side / 2)), Some(n));
            assert!(top >= 4 && top + side <= PLACE[3] - 4);
        }
        assert_eq!(touched((640, 400)), None);
    }

    #[test]
    fn how_it_looks() {
        let (Ok(font), Ok(update), Ok(out)) = (std::env::var("FONT"), std::env::var("UPDATE"), std::env::var("OUT")) else { return };
        let mut canvas = Canvas::new(std::fs::read(font).unwrap().leak()).unwrap();
        let kept = std::env::temp_dir().join("cinto-teste.bin").to_string_lossy().into_owned();
        let _ = std::fs::remove_file(&kept);
        let all = pictures(&update, &kept);
        assert!(all.len() > 60 && all.contains_key(&0x3365) && all.contains_key(&0x334F), "{}", all.len());
        assert_eq!(pictures("nada", &kept), all);
        println!("cinto: {} desenhos", all.len());
        let (pixels, wide, high) = draw(&mut canvas, &all, &[0x334F, 0x3353, EMPTY, 0x3365, 0x2500, 0x3363], 0x3357, ["A: devolver ao bolso", "Y: jogar fora"]);
        assert_eq!(pixels.len(), (wide * high * 4) as usize);
        std::fs::write(format!("{out}/cinto-{wide}x{high}.raw"), pixels).unwrap();
    }
}
