//! marks fossils for the player at the museum: all there are when they're to be assessed, and the ones that just were when
//! something's to be donated. What's marked is only given once the player confirms it, and any can be unmarked b4

use super::pockets::{shelf, Pockets, SLOTS};

/// a fossil nobody has looked at yet, and those that have a name
const UNKNOWN: u32 = 0x202A;
fn known(item: u32) -> bool {
    (0x3130..=0x3172).contains(&item)
}

/// the screen's to stand still b4 it takes a finger, which then stays and is away for so long:
/// the title doesn't see one that's back too soon. One that did nothing comes again
const STILL: u32 = 24;
const DOWN: u32 = 5;
const EACH: u32 = 30;
const TRIES: u32 = 3;

/// where each of the pockets is on the bottom screen under a question
fn slot(i: usize) -> (i32, i32) {
    match i {
        0..=3 => ([34, 85, 235, 286][i], 103),
        _ => ([34, 85, 135, 185, 235, 286][(i - 4) % 6], 145 + 42 * ((i - 4) / 6) as i32),
    }
}

fn at(pixels: &[u8], (x, y): (i32, i32)) -> [u8; 3] {
    let at = (y * 320 + x) as usize * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// the owl's asking, by the green behind his face. At the shop fossils are for sale
fn owl(pixels: &[u8]) -> bool {
    const POINTS: [(i32, i32); 5] = [(58, 12), (58, 17), (26, 32), (26, 37), (26, 47)];
    pixels.len() >= 320 * 240 * 4 && POINTS.iter().filter(|&&point| at(pixels, point).iter().zip([0xCE, 0xDF, 0x42]).all(|(a, b)| a.abs_diff(b) <= 24)).count() >= 4
}

/// it's marked, by the yellow around it
fn marked(pixels: &[u8], i: usize) -> bool {
    let (x, y) = slot(i);
    [(x - 20, y), (x, y + 18), (x + 20, y)].iter().filter(|&&point| { let [r, g, b] = at(pixels, point); r > 215 && g > 160 && b < 120 }).count() >= 2
}

/// what isn't asked for is dark
fn bright(pixels: &[u8], i: usize) -> bool {
    let (x, y) = slot(i);
    at(pixels, (x - 15, y))[1] > 185
}

#[derive(Default)]
pub struct Museum {
    /// the places that had fossils to be assessed in this talk
    assessed: [bool; SLOTS],
    stood: u32,
    /// what's still to be marked, last first, and since when it's the turn of that one. None till the screen's been read
    left: Option<Vec<usize>>,
    ran: u32,
}

pub enum Marks {
    Nothing,
    /// the player waits a moment, a finger may be on the screen
    Marking(Option<(u16, u16)>),
    /// that was all, the question's answer comes next
    Done,
}

impl Museum {
    /// each frame. `asked` is whether the pockets are there to pick from, w/ the player walking a talk is over
    pub fn step(&mut self, asked: bool, walking: bool, pixels: &[u8], pockets: impl FnOnce() -> Pockets, mut has: impl FnMut(u32) -> bool) -> Marks {
        if walking {
            self.assessed = Default::default();
        }
        if !asked {
            (self.stood, self.left) = (0, None);
            return Marks::Nothing;
        }
        self.stood += 1;
        if self.stood < STILL {
            return Marks::Nothing;
        }
        let left = match &mut self.left {
            Some(left) => left,
            None => {
                let mut marks = Vec::new();
                if owl(pixels) {
                    let pockets = pockets();
                    let unknown: Vec<usize> = (0..SLOTS).filter(|&i| pockets[i] == UNKNOWN && bright(pixels, i)).collect();
                    if unknown.is_empty() {
                        // one of each, and none the museum has
                        for i in 0..SLOTS {
                            let new = self.assessed[i] && known(pockets[i]) && bright(pixels, i) && !shelf(pockets[i]).is_some_and(&mut has);
                            if new && !marks.iter().any(|&m: &usize| pockets[m] == pockets[i]) {
                                marks.push(i);
                            }
                        }
                    } else {
                        self.assessed = std::array::from_fn(|i| unknown.contains(&i));
                        marks = unknown;
                    }
                }
                marks.reverse();
                self.ran = 0;
                self.left.insert(marks)
            }
        };
        let Some(&next) = left.last() else { return Marks::Nothing };
        self.ran += 1;
        if self.ran % EACH < DOWN && !marked(pixels, next) {
            let (x, y) = slot(next);
            return Marks::Marking(Some((x as u16, y as u16)));
        }
        // (the latest look at the screen may be some frames old)
        if self.ran > DOWN + 6 && marked(pixels, next) || self.ran % EACH == 0 && self.ran >= EACH * TRIES {
            left.pop();
            self.ran = 0;
            if left.is_empty() {
                return Marks::Done;
            }
        }
        Marks::Marking(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(lit: &[usize]) -> Vec<u8> {
        let mut out = vec![0; 320 * 240 * 4];
        for point in [(58, 12), (58, 17), (26, 32), (26, 37), (26, 47)] {
            out[(point.1 * 320 + point.0) * 4..][..3].copy_from_slice(&[0xCE, 0xDF, 0x42]);
        }
        for &i in lit {
            let (x, y) = slot(i);
            out[((y * 320 + x - 15) * 4) as usize..][..3].copy_from_slice(&[0x52, 0xE7, 0xC6]);
        }
        out
    }

    fn taps(museum: &mut Museum, pixels: &[u8], pockets: Pockets, has: &[u32]) -> Vec<(u16, u16)> {
        let mut out: Vec<(u16, u16)> = Vec::new();
        let mut done = 0;
        let mut pixels = pixels.to_vec();
        for n in 0..900 {
            // seen a while later, and the third finger not at all
            if let Some(&(x, y)) = out.last().filter(|_| n % 9 == 0 && (out.len() != 3 || n > 300)) {
                for (x, y) in [(x - 20, y), (x, y + 18)] {
                    pixels[(y as usize * 320 + x as usize) * 4..][..3].copy_from_slice(&[0xFF, 0xBE, 0]);
                }
            }
            match museum.step(true, false, &pixels, || pockets, |at| has.iter().any(|&item| shelf(item) == Some(at))) {
                Marks::Marking(Some(at)) if out.last() != Some(&at) => out.push(at),
                Marks::Done => done += 1,
                _ => {}
            }
        }
        assert_eq!(done, !out.is_empty() as u32);
        museum.step(false, false, &pixels, || pockets, |_| false);
        out
    }

    #[test]
    fn fossils_are_marked_to_be_assessed_and_then_to_be_donated() {
        let mut museum = Museum::default();
        let mut pockets = [0x7FFE; SLOTS];
        (pockets[0], pockets[3], pockets[4], pockets[15], pockets[7], pockets[9]) = (0x3140, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN, 0x22E3);
        assert_eq!(taps(&mut museum, &screen(&[3, 4, 7, 15]), pockets, &[]), [(286, 103), (34, 145), (185, 145), (286, 187)]);
        // two alike and one the museum has: only what's new, and not the one that was there all along
        (pockets[3], pockets[4], pockets[7], pockets[15]) = (0x3131, 0x3131, 0x3150, 0x3171);
        assert_eq!(taps(&mut museum, &screen(&[0, 3, 4, 7, 9, 15]), pockets, &[0x3150]), [(286, 103), (286, 187)]);
        // the talk's over
        museum.step(false, true, &[], || unreachable!(), |_| false);
        assert_eq!(taps(&mut museum, &screen(&[0, 3, 4, 9]), pockets, &[]), []);
        // the shop asks too
        assert_eq!(taps(&mut museum, &vec![200; 320 * 240 * 4], [UNKNOWN; SLOTS], &[]), []);
    }
}
