//! screens of the bottom one that go over the whole scene, big and in the middle, and are gone thru w/ the D-pad:
//! the clock's two and the pockets w/ their tabs

use super::shortcuts::{self, Menu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    Date,
    Time,
    /// month and day alone
    Birthday,
    Pockets,
    Letters,
    /// the letters beside the house's box
    Mail,
    Designs,
    Catalog,
    /// the pockets' or the designs' cloth w/ something else on it: shown, the title's own pointer goes over it
    Other,
}

impl Board {
    /// one of those w/ fields to go up and down in
    pub fn clock(self) -> bool {
        matches!(self, Board::Date | Board::Time | Board::Birthday)
    }
}

/// something to pick: its box on the bottom screen, how round it is and where to tap for it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub from: [i32; 4],
    pub radius: i32,
    pub tap: (u16, u16),
    /// where up and down tap instead of leaving it
    pub steps: Option<[(u16, u16); 2]>,
}

/// four fifths of the whole screen's three times, in fifths
pub const SIZE: i32 = 12;
/// the window's left, top, right and bottom of a board
pub const PLACE: [i32; 4] = [256, 72, 1024, 648];

fn at(pixels: &[u8], x: i32, y: i32) -> [u8; 3] {
    let at = (y * 320 + x) as usize * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// the yellow w/ the orange clocks behind the clock's screens
fn yellow([r, g, b]: [u8; 3]) -> bool {
    r >= 235 && g >= 140 && b < 78
}

/// which clock screen, by its icon, the dark balloon and the pads under it
fn clock(pixels: &[u8]) -> Option<Board> {
    let near = |x, y, want: [u8; 3]| at(pixels, x, y).iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 24);
    if near(46, 32, [231, 4, 0]) && near(30, 20, [255, 138, 140]) && near(160, 60, [82, 65, 16]) {
        let pads = near(80, 130, [255, 223, 115]) && near(240, 130, [255, 223, 115]) && yellow(at(pixels, 5, 130)) && yellow(at(pixels, 315, 130));
        return pads.then_some(Board::Birthday);
    }
    if !(near(46, 32, [16, 199, 173]) && near(30, 20, [165, 219, 222]) && near(160, 60, [82, 60, 8])) {
        return None;
    }
    let pad = |x| near(x, 130, [255, 223, 115]);
    match (pad(5), pad(315)) {
        (true, true) => Some(Board::Date),
        (false, false) if pad(195) && yellow(at(pixels, 5, 130)) => Some(Board::Time),
        _ => None,
    }
}

/// how many of the points are within `near` of their colour
fn like(pixels: &[u8], points: &[(i32, i32, [u8; 3])], near: u8) -> usize {
    points.iter().filter(|&&(x, y, want)| at(pixels, x, y).iter().zip(want).all(|(a, b)| a.abs_diff(b) <= near)).count()
}

/// the pockets, the letters and the designs, any of them may have a menu over some of it
fn bag(pixels: &[u8]) -> Option<Board> {
    const EDGES: [(i32, i32); 6] = [(3, 130), (316, 130), (4, 165), (316, 165), (4, 200), (316, 200)];
    let cloth = |colour, near| like(pixels, &EDGES.map(|(x, y)| (x, y, colour)), near) >= 4;
    let (green, pink) = (cloth([42, 168, 58], 40), cloth([250, 120, 184], 44));
    if !green && !pink {
        return None;
    }
    let tabs = like(pixels, &[(10, 8, [123, 219, 0]), (62, 8, [255, 105, 206]), (112, 8, [99, 101, 255]), (310, 8, [255, 166, 99])], 32) >= 2;
    let letters = like(pixels, &[(24, 14, [255, 182, 82]), (296, 14, [255, 182, 82]), (160, 105, [247, 255, 181]), (34, 93, [198, 44, 41])], 32) >= 3;
    Some(match () {
        _ if tabs && pink => Board::Designs,
        _ if tabs => Board::Pockets,
        _ if letters => Board::Letters,
        _ => Board::Other,
    })
}

/// the mailbox, by its blue. A menu may be over some of it
fn mail(pixels: &[u8]) -> Option<Board> {
    const BLUE: [u8; 3] = [24, 89, 140];
    let points = [(2, 40, BLUE), (317, 40, BLUE), (22, 27, BLUE), (160, 125, BLUE), (12, 165, [255, 199, 123]), (160, 230, [247, 255, 181])];
    (like(pixels, &points[..2], 24) == 2 && like(pixels, &points, 24) >= 5).then_some(Board::Mail)
}

pub fn find(pixels: &[u8]) -> Option<Board> {
    clock(pixels).or_else(|| bag(pixels)).or_else(|| mail(pixels)).or_else(|| (shortcuts::menu(pixels)? == Menu::Catalog).then_some(Board::Catalog))
}

/// a menu of the title's is open over a board, by the orange pointer on its cream: the pad works on it by itself
fn asking(pixels: &[u8]) -> bool {
    let cream = |[r, g, b]: [u8; 3]| r >= 250 && g >= 240 && (165..=205).contains(&b);
    let orange = |[r, g, b]: [u8; 3]| r >= 250 && (70..=212).contains(&g) && b <= 34;
    let mut rows = 0;
    for y in 2..238 {
        let mut x = 1;
        while x < 290 {
            let from = x;
            while x < 290 && orange(at(pixels, x, y)) {
                x += 1;
            }
            // its edge is a pixel or two of another shade, a letter's strokes are thinner and their line's longer
            rows += ((5..=14).contains(&(x - from)) && (from - 4..from - 1).all(|x| x < 0 || cream(at(pixels, x, y))) && (x + 2..x + 4).all(|x| cream(at(pixels, x, y)))) as u32;
            x += 1;
        }
    }
    rows >= 5
}

/// the clock's yellow w/ nothing recognized yet
pub fn coming(pixels: &[u8]) -> bool {
    (0..40).filter(|i| yellow(at(pixels, 4 + i * 8, 86))).count() >= 30
}

/// the picture w/ how much of it shows, colours already multiplied by it
pub fn cut_out(board: Board, pixels: &[u8]) -> Vec<u8> {
    let mut out = pixels[..320 * 240 * 4].to_vec();
    out.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    let clear = |out: &mut Vec<u8>, i: usize| out[i * 4..][..4].fill(0);
    if !board.clock() && board != Board::Mail {
        // a bag has its own cloth, only its corners go
        const ROUND: i32 = 12;
        for y in 0..ROUND {
            for x in 0..ROUND {
                let (across, down) = (ROUND as f32 - x as f32 - 0.5, ROUND as f32 - y as f32 - 0.5);
                if across.hypot(down) > ROUND as f32 {
                    for (x, y) in [(x, y), (319 - x, y), (x, 239 - y), (319 - x, 239 - y)] {
                        clear(&mut out, (y * 320 + x) as usize);
                    }
                }
            }
        }
        return out;
    }
    // the yellow that reaches the edge, what's inside a pad stays
    let behind = |i: usize| {
        let pixel = [pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2]];
        if board == Board::Mail { shortcuts::check(&pixel) } else { yellow(pixel) }
    };
    let around = |i: usize| {
        let (x, y) = (i % 320, i / 320);
        [(x > 0).then(|| i - 1), (x < 319).then(|| i + 1), (y > 0).then(|| i - 320), (y < 239).then(|| i + 320)].into_iter().flatten()
    };
    let mut gone = vec![false; 320 * 240];
    let mut queue: Vec<usize> = (0..320 * 240).filter(|i| (i % 320 == 0 || i % 320 == 319 || i / 320 == 239 || (i / 320 == 84)) && behind(*i)).collect();
    queue.iter().for_each(|&i| gone[i] = true);
    while let Some(i) = queue.pop() {
        for next in around(i) {
            if !gone[next] && behind(next) {
                gone[next] = true;
                queue.push(next);
            }
        }
    }
    // specks of the clocks' edges that the colour missed
    let mut seen = gone.clone();
    for start in 0..gone.len() {
        if seen[start] {
            continue;
        }
        let mut piece = vec![start];
        seen[start] = true;
        let mut next = 0;
        while next < piece.len() {
            for i in around(piece[next]) {
                if !seen[i] {
                    seen[i] = true;
                    piece.push(i);
                }
            }
            next += 1;
        }
        if piece.len() < 120 {
            piece.iter().for_each(|&i| gone[i] = true);
        }
    }
    (0..gone.len()).filter(|&i| gone[i]).for_each(|i| clear(&mut out, i));
    out
}

/// what there is to pick, in the order A goes thru a clock's
pub fn targets(board: Board, pixels: &[u8]) -> Vec<Target> {
    let button = |from: [i32; 4], radius: i32| Target { from, radius, tap: ((from[0] + from[2] / 2) as u16, (from[1] + from[3] / 2) as u16), steps: None };
    let field = |x: i32, width: i32, middle: u16| Target { from: [x, 90, width, 107], radius: 38, tap: (middle, 102), steps: Some([(middle, 102), (middle, 182)]) };
    // the tab it's on would close it
    let here = match board { Board::Pockets => 0, Board::Designs => 1, _ => 2 };
    let tabs = [button([8, 0, 42, 23], 10), button([58, 0, 42, 23], 10), button([107, 0, 43, 23], 10), button([272, 0, 44, 23], 10)].into_iter().enumerate().filter(move |(i, _)| *i != here).map(|(_, tab)| tab);
    let mut out = Vec::new();
    if matches!(board, Board::Pockets | Board::Letters | Board::Mail | Board::Designs) && asking(pixels) {
        return out;
    }
    let slots = || {
        let rows = [(113, &[34, 85, 235, 286][..]), (155, &[34, 85, 135, 185, 235, 286]), (197, &[34, 85, 135, 185, 235, 286])];
        rows.into_iter().flat_map(|(y, xs)| xs.iter().map(move |x| (*x, y)))
    };
    match board {
        Board::Other => {}
        Board::Letters => {
            out.extend([(68, 25), (84, 66)].iter().flat_map(|&(x, y)| (0..5).map(move |i| (x + 44 * i, y))).map(|(x, y)| button([x - 18, y - 18, 36, 36], 6)));
            out.push(button([3, 79, 64, 30], 15));
            // the pockets make room for the letters above
            out.extend(slots().map(|(x, y)| button([x - 19, y - 1, 38, 38], 19)));
        }
        Board::Mail => {
            let row = |x: i32, y: i32, wide: i32| (0..5).map(move |i| button([x + wide * i / 4 - 18, y - 18, 36, 36], 6));
            out.extend(row(100, 22, 176).chain(row(86, 64, 176)));
            out.push(button([102, 91, 116, 28], 14));
            out.extend(row(65, 153, 175).chain(row(79, 194, 175)));
        }
        Board::Date => out.extend([field(1, 88, 48), field(90, 85, 130), field(176, 143, 244), button([201, 209, 116, 29], 14)]),
        Board::Birthday => out.extend([field(68, 88, 116), field(163, 88, 204), button([102, 209, 116, 29], 14)]),
        Board::Time => out.extend([field(17, 91, 65), field(108, 89, 149), field(205, 96, 253), button([201, 209, 116, 29], 14), button([3, 209, 116, 29], 14)]),
        Board::Pockets => {
            out.extend(slots().map(|(x, y)| button([x - 19, y - 19, 38, 38], 19)));
            out.extend([button([26, 50, 66, 34], 16), button([112, 30, 96, 96], 48), button([214, 50, 100, 34], 16)]);
            out.extend(tabs);
        }
        Board::Designs => {
            out.extend([81, 146].iter().flat_map(|y| (0..5).map(move |i| (36 + 62 * i, *y))).map(|(x, y)| button([x - 29, y - 29, 58, 58], 6)));
            out.extend(tabs);
        }
        Board::Catalog => {
            // the cells slide w/ the page, their fill is much lighter than what's between them
            let light = |x: i32| at(pixels, x, 80).iter().map(|&c| c as u32).sum::<u32>() > 540;
            let mut x = 0;
            while x < 320 {
                let from = x;
                while x < 320 && light(x) {
                    x += 1;
                }
                if x - from >= 28 {
                    out.extend([90, 135, 182].iter().map(|y| button([(from + x) / 2 - 20, y - 20, 40, 40], 10)));
                }
                x += 1;
            }
            out.extend([button([2, 36, 104, 25], 10), button([107, 36, 104, 25], 10), button([212, 36, 104, 25], 10)]);
            out.extend([button([26, 204, 20, 27], 6), button([274, 204, 20, 27], 6)]);
            out.extend(tabs);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// the nearest target that way, itself when there's none
pub fn next(targets: &[Target], pick: usize, way: Way) -> usize {
    let middle = |t: &Target| (t.from[0] + t.from[2] / 2, t.from[1] + t.from[3] / 2);
    let Some(from) = targets.get(pick).map(middle) else { return 0 };
    // a clock's fields sit in a row that ends at its button, the one to go back is before them
    let fields = targets.iter().filter(|t| t.steps.is_some()).count();
    if fields > 0 {
        match way {
            Way::Right if pick < fields => return pick + 1,
            Way::Left if pick == 0 => return if targets.len() > fields + 1 { fields + 1 } else { 0 },
            Way::Left if pick < fields => return pick - 1,
            Way::Left if pick == fields && targets.len() == fields + 1 => return fields - 1,
            _ => {}
        }
    }
    let far = |t: &Target| {
        let (x, y) = middle(t);
        let (across, down) = (x - from.0, y - from.1);
        let (along, off) = match way {
            Way::Left => (-across, down.abs()),
            Way::Right => (across, down.abs()),
            Way::Up => (-down, across.abs()),
            Way::Down => (down, across.abs()),
        };
        // one well off to the side only when nothing's ahead
        (along > 6).then(|| (off > 2 * along) as i32 * 10_000 + along + 2 * off)
    };
    targets.iter().enumerate().filter_map(|(i, t)| Some((far(t)?, i))).min().map_or(pick, |(_, i)| i)
}

/// a finger on the window as one on the bottom screen
pub fn touch((x, y): (i32, i32)) -> Option<(u16, u16)> {
    let inside = (PLACE[0]..PLACE[2]).contains(&x) && (PLACE[1]..PLACE[3]).contains(&y);
    inside.then(|| (((x - PLACE[0]) * 5 / SIZE) as u16, ((y - PLACE[1]) * 5 / SIZE) as u16))
}

/// how long a tap lasts at least, and how soon a held direction moves again
const TAP: u32 = 6;
const AGAIN: [u32; 2] = [22, 9];

/// the D-pad, the stick and A on a board
#[derive(Default)]
pub struct Picker {
    board: Option<Board>,
    pub pick: usize,
    before: u8,
    held_for: u32,
    tapping: Option<((u16, u16), u32, u8)>,
}

impl Picker {
    /// what's held as left, right, up, down, A, B; where to tap comes back
    pub fn step(&mut self, board: Board, targets: &[Target], held: [bool; 6]) -> Option<(u16, u16)> {
        let held = held.iter().enumerate().fold(0u8, |all, (i, &on)| all | (on as u8) << i);
        if self.board != Some(board) {
            // what was held on the way in does nothing here
            (self.pick, self.before, self.tapping) = (0, held, None);
            self.board = Some(board);
        }
        if targets.is_empty() {
            // the title's own for now, back to the same one after
            (self.before, self.held_for, self.tapping) = (held, 0, None);
            return None;
        }
        self.pick = self.pick.min(targets.len() - 1);
        self.held_for = if held == self.before { self.held_for + 1 } else { 0 };
        let pressed = held & !self.before;
        self.before = held;
        // a tap goes on for as long as its button's held: the title counts faster and faster under a finger
        if let Some((at, ran, button)) = &mut self.tapping {
            *ran += 1;
            if *ran <= TAP || held & *button != 0 {
                return Some(*at);
            }
            self.tapping = None;
            return None;
        }
        let target = *targets.get(self.pick)?;
        let again = self.held_for >= AGAIN[0] && (self.held_for - AGAIN[0]) % AGAIN[1] == 0;
        let mut tap = |at: (u16, u16), button: u8| {
            self.tapping = Some((at, 1, button));
            Some(at)
        };
        for (i, way) in [Way::Left, Way::Right, Way::Up, Way::Down].into_iter().enumerate() {
            let bit = 1u8 << i;
            if let (Some(steps), true, true) = (target.steps, i >= 2, pressed & bit != 0) {
                return tap(steps[i - 2], bit);
            }
            if pressed & bit != 0 || (again && held == bit && !(target.steps.is_some() && i >= 2)) {
                self.pick = next(targets, self.pick, way);
                return None;
            }
        }
        if pressed & 16 != 0 {
            if target.steps.is_some() {
                self.pick += 1;
                return None;
            }
            return tap(target.tap, 16);
        }
        if pressed & 32 != 0 && board == Board::Time {
            return tap(targets[4].tap, 32);
        }
        None
    }

    pub fn leave(&mut self) {
        (self.board, self.tapping) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [bool; 6] = [false; 6];
    fn one(i: usize) -> [bool; 6] {
        std::array::from_fn(|n| n == i)
    }

    #[test]
    fn the_clock_is_set_w_the_pad() {
        let targets = targets(Board::Date, &[]);
        let mut picker = Picker::default();
        // A still down from the dialog before
        assert_eq!(picker.step(Board::Date, &targets, one(4)), None);
        assert_eq!(picker.pick, 0);
        picker.step(Board::Date, &targets, NONE);
        assert_eq!(picker.step(Board::Date, &targets, one(2)), Some((48, 102)));
        for _ in 0..100 {
            assert_eq!(picker.step(Board::Date, &targets, one(2)), Some((48, 102)));
        }
        assert_eq!(picker.step(Board::Date, &targets, NONE), None);
        assert_eq!(picker.step(Board::Date, &targets, one(1)), None);
        assert_eq!(picker.pick, 1);
        for want in [2, 3] {
            picker.step(Board::Date, &targets, NONE);
            assert_eq!(picker.step(Board::Date, &targets, one(4)), None);
            assert_eq!(picker.pick, want);
        }
        picker.step(Board::Date, &targets, NONE);
        assert_eq!(picker.step(Board::Date, &targets, one(4)), Some((259, 223)));
        // the next screen starts over, w/ A still down
        let time = super::targets(Board::Time, &[]);
        assert_eq!(picker.step(Board::Time, &time, one(4)), None);
        assert_eq!(picker.pick, 0);
    }

    #[test]
    fn up_from_the_first_slot_is_the_letters() {
        let targets = targets(Board::Pockets, &[0; 320 * 240 * 4]);
        assert_eq!(targets[next(&targets, 0, Way::Up)].tap, (59, 67));
    }

    #[test]
    fn every_target_can_be_reached() {
        for board in [Board::Date, Board::Time, Board::Birthday, Board::Pockets, Board::Letters, Board::Designs] {
            let targets = targets(board, &[0; 320 * 240 * 4]);
            let mut reached = vec![0];
            let mut done = 0;
            while done < reached.len() {
                let from = reached[done];
                for way in [Way::Left, Way::Right, Way::Up, Way::Down] {
                    if targets[from].steps.is_some() && matches!(way, Way::Up | Way::Down) {
                        continue;
                    }
                    let to = next(&targets, from, way);
                    if !reached.contains(&to) {
                        reached.push(to);
                    }
                }
                done += 1;
            }
            assert_eq!(reached.len(), targets.len(), "{board:?} {reached:?}");
        }
    }
}
