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
    /// the letters at the post office, under the red box for those to be sent
    Post,
    Designs,
    Catalog,
    /// the pockets under somebody's question, to pick from: what to sell, what to hand over
    Choose,
    /// the machine by the town hall that gives out coupons, all of its screens
    Coupons,
    /// the red tab: the player's card and what the town's doing for coupons, w/ or w/o a balloon that tells about them
    Card,
    /// a number put in w/ its keys, the bank's machine: the title only takes a finger there
    Number,
    /// anything not known here, the amiibo's among them: beside whoever's talking, the title's own buttons work it
    Aside,
    /// the pockets' or the designs' cloth w/ something else on it: shown, the title's own pointer goes over it
    Other,
}

impl Board {
    /// a bag of the player's own, open: what's moved there is moved by hand
    pub fn bag(self) -> bool {
        !self.clock() && !matches!(self, Board::Choose | Board::Post | Board::Coupons | Board::Number | Board::Card | Board::Aside)
    }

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
    /// where A takes it instead, w/ a finger that stays on the screen
    pub to: Option<(u16, u16)>,
    /// Y picks this up, and goes on to that one of the targets w/ it
    pub grab: Option<usize>,
}

/// of the pockets' targets, those something can be let go on: the places, the letters, the player and the wallet
const PUTS: usize = 19;
const WALLET: usize = 18;
/// there's nothing here, what's let go goes back to its place
const NOWHERE: (u16, u16) = (160, 226);

/// what's in each of the pockets can be picked up, bells as if for the wallet
pub fn grabs(targets: &mut [Target], pockets: &super::pockets::Pockets) {
    for (i, (target, &item)) in targets.iter_mut().zip(pockets).enumerate() {
        target.grab = match item {
            super::pockets::EMPTY => None,
            _ if super::pockets::bells(item).is_some() => Some(WALLET),
            _ => Some(i),
        };
    }
}

/// four fifths of the whole screen's three times, in fifths
pub const SIZE: i32 = 12;
/// the window's left, top, right and bottom of a board
pub const PLACE: [i32; 4] = [256, 72, 1024, 648];
/// the same w/ a message of the title's on the top screen, whose balloon starts at 450: all of it right above that
const SMALL: i32 = 9;
const ABOVE: [i32; 4] = [352, 8, 928, 440];

/// up at the right, over the balloon and clear of who's in the middle
const ASIDE: [i32; 4] = [696, 8, 1272, 440];

/// where a board is, and its size in fifths
pub fn place(board: Board, above: bool) -> ([i32; 4], i32) {
    match board {
        Board::Aside => (ASIDE, SMALL),
        _ if above => (ABOVE, SMALL),
        _ => (PLACE, SIZE),
    }
}

/// a screen nobody knows goes aside, unless the player's walking around under it: then it's only there to be glanced at
#[derive(Default)]
pub struct Aside {
    walked: u32,
}

impl Aside {
    /// longer than a menu's pointer is moved for
    const WALK: u32 = 40;

    /// each frame: if there's such a screen, and if the left stick's pushed. Whether it goes aside
    pub fn step(&mut self, unknown: bool, pushed: bool) -> bool {
        self.walked = match () {
            _ if !unknown => 0,
            _ if self.walked >= Self::WALK => self.walked,
            _ if pushed => self.walked + 1,
            _ => 0,
        };
        unknown && self.walked < Self::WALK
    }
}

/// whether the title has a message up over its menus, "Your wallet is full" say
pub fn message(mut read: impl FnMut(u32, &mut [u8])) -> bool {
    let mut has = [0u8];
    read(0x98_B04C, &mut has);
    has[0] & 0x10 != 0
}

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

/// the bright buttons down at the sides
fn teal([r, g, b]: [u8; 3]) -> bool {
    r < 120 && g > 170 && b > 170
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
        // the left one of its two buttons and the dark balloon above, its letters or an item's name may be over a point
        _ if green && teal(at(pixels, 10, 212)) && teal(at(pixels, 110, 212)) && [(280, 12), (300, 40), (200, 60), (100, 12)].iter().filter(|&&(x, y)| at(pixels, x, y).iter().all(|&c| c < 90)).count() >= 3 => Board::Choose,
        _ => Board::Other,
    })
}

/// the mailbox, by its blue. A menu may be over some of it
fn mail(pixels: &[u8]) -> Option<Board> {
    const BLUE: [u8; 3] = [24, 89, 140];
    let points = [(2, 40, BLUE), (317, 40, BLUE), (22, 27, BLUE), (160, 125, BLUE), (12, 165, [255, 199, 123]), (160, 230, [247, 255, 181])];
    (like(pixels, &points[..2], 24) == 2 && like(pixels, &points, 24) >= 5).then_some(Board::Mail)
}

/// the ten places of the red box at the post office, and the ten of what's carried
const SENT: [(i32, i32, i32); 2] = [(100, 22, 5), (86, 64, 5)];
const CARRIED: [(i32, i32, i32); 2] = [(65, 140, 5), (79, 182, 5)];
fn places(rows: [(i32, i32, i32); 2]) -> impl Iterator<Item = (i32, i32)> {
    rows.into_iter().flat_map(|(x, y, many)| (0..many).map(move |i| (x + 44 * i, y)))
}

/// the post office's counter, by its red box. A menu may be over some of it
fn post(pixels: &[u8]) -> Option<Board> {
    const RED: [u8; 3] = [222, 40, 41];
    const PINK: [u8; 3] = [255, 150, 132];
    let points = [(2, 40, RED), (317, 40, RED), (44, 27, RED), (160, 97, RED), (12, 60, PINK), (307, 60, PINK), (20, 140, [255, 182, 82]), (310, 140, [255, 186, 92])];
    (like(pixels, &points[..2], 24) == 2 && like(pixels, &points, 24) >= 7).then_some(Board::Post)
}

/// the coupon machine's: its sky and grass, there's always something of them around the card
fn coupons(pixels: &[u8]) -> bool {
    const SKY: [u8; 3] = [123, 219, 255];
    let grass = |x, y| { let [r, g, b] = at(pixels, x, y); r < 100 && g > 95 && b < 80 && g > r + 40 };
    like(pixels, &[(4, 8, SKY), (160, 4, SKY), (300, 4, SKY), (316, 100, SKY), (5, 100, SKY)], 12) == 5 && [(5, 200), (5, 236), (200, 236), (316, 236)].iter().filter(|&&(x, y)| grass(x, y)).count() >= 3
}

/// the red tab's two pages, by their own tabs: true, and false for one that's dark behind a balloon
fn card(pixels: &[u8]) -> Option<bool> {
    const ORANGE: [u8; 3] = [247, 109, 16];
    const PURPLE: [u8; 3] = [189, 65, 132];
    if like(pixels, &[(20, 48, ORANGE), (60, 38, ORANGE), (150, 48, ORANGE), (170, 48, PURPLE), (190, 40, PURPLE), (300, 48, PURPLE)], 20) >= 5 {
        return Some(true);
    }
    // it fades between one balloon and the next, all of it alike
    let lit = [(10, 8, [123, 219, 0]), (62, 8, [255, 105, 206]), (112, 8, [99, 101, 255]), (202, 8, [231, 52, 49]), (310, 8, [255, 166, 99]), (3, 130, [255, 168, 148]), (316, 130, [255, 168, 148])];
    let faded = |tenths: u32| lit.map(|(x, y, colour): (i32, i32, [u8; 3])| (x, y, colour.map(|c| (c as u32 * tenths / 10) as u8)));
    (5..=10).any(|tenths| like(pixels, &faded(tenths), 24) >= 6).then_some(false)
}

/// a row of the red tab's that's been picked is yellow
fn chosen([r, g, b]: [u8; 3]) -> bool {
    r > 240 && g > 240 && b < 120
}

/// the red tab tells about one of its rows on the top screen
pub fn telling(pixels: &[u8]) -> bool {
    card(pixels) == Some(true) && (62..236).filter(|&y| chosen(at(pixels, 16, y))).count() >= 20 && like(pixels, &[(9, 100, [173, 231, 239]), (310, 100, [156, 227, 239])], 24) < 2
}

/// what's told there would be under the board, which leaves till a button brings it back
#[derive(Default)]
pub struct Away {
    told: bool,
    away: bool,
    /// a row was picked again, frames since
    again: u32,
}

impl Away {
    /// a tap's time and the title's for it
    const AGAIN: u32 = 20;

    /// each frame: if it's telling, a button or a finger just went down, and if A did on one of the rows
    pub fn step(&mut self, telling: bool, pressed: bool, row: bool) -> bool {
        if telling && !self.told {
            self.away = true;
        } else if self.away && pressed {
            self.away = false;
        } else if telling && row {
            self.again = 1;
        }
        if self.again > 0 {
            self.again += 1;
            if self.again > Self::AGAIN {
                (self.again, self.away) = (0, telling);
            }
        }
        self.told = telling;
        self.away &= telling;
        self.away
    }
}

/// the keys w/ their wooden frame, over two buttons
fn number(pixels: &[u8]) -> bool {
    const FRAME: [u8; 3] = [185, 113, 53];
    const WOOD: [u8; 3] = [231, 164, 74];
    teal(at(pixels, 10, 212)) && teal(at(pixels, 308, 212)) && like(pixels, &[(70, 120, FRAME), (250, 120, FRAME), (131, 118, WOOD), (131, 145, WOOD), (188, 132, WOOD), (216, 186, WOOD)], 24) >= 5
}

/// an amiibo is asked for: the yellow box that says so and the console drawn under it
pub fn amiibo(pixels: &[u8]) -> bool {
    const YELLOW: [u8; 3] = [255, 247, 123];
    pixels.len() >= 320 * 240 * 4
        && like(pixels, &[(20, 10, YELLOW), (160, 8, YELLOW), (300, 10, YELLOW), (300, 100, YELLOW), (14, 100, YELLOW), (160, 104, YELLOW)], 12) >= 5
        && like(pixels, &[(200, 140, [214, 207, 206])], 24) == 1
}

pub fn find(pixels: &[u8]) -> Option<Board> {
    clock(pixels).or_else(|| card(pixels).map(|_| Board::Card)).or_else(|| coupons(pixels).then_some(Board::Coupons)).or_else(|| number(pixels).then_some(Board::Number)).or_else(|| bag(pixels)).or_else(|| mail(pixels)).or_else(|| post(pixels)).or_else(|| (shortcuts::menu(pixels)? == Menu::Catalog).then_some(Board::Catalog))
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
    if !board.clock() && !matches!(board, Board::Mail | Board::Post) {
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
        if matches!(board, Board::Mail | Board::Post) { shortcuts::check(&pixel) } else { yellow(pixel) }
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
    let button = |from: [i32; 4], radius: i32| Target { from, radius, tap: ((from[0] + from[2] / 2) as u16, (from[1] + from[3] / 2) as u16), steps: None, to: None, grab: None };
    let field = |x: i32, width: i32, middle: u16| Target { from: [x, 90, width, 107], radius: 38, tap: (middle, 102), steps: Some([(middle, 102), (middle, 182)]), to: None, grab: None };
    // the tab it's on would close it
    let here = match board { Board::Pockets => 0, Board::Designs => 1, Board::Card => 3, _ => 2 };
    let tabs = [button([8, 0, 42, 23], 10), button([58, 0, 42, 23], 10), button([107, 0, 43, 23], 10), button([157, 0, 44, 23], 10), button([272, 0, 44, 23], 10)].into_iter().enumerate().filter(move |(i, _)| *i != here).map(|(_, tab)| tab);
    let mut out = Vec::new();
    if matches!(board, Board::Pockets | Board::Choose | Board::Letters | Board::Mail | Board::Post | Board::Designs) && asking(pixels) {
        return out;
    }
    let slots = || {
        let rows = [(113, &[34, 85, 235, 286][..]), (155, &[34, 85, 135, 185, 235, 286]), (197, &[34, 85, 135, 185, 235, 286])];
        rows.into_iter().flat_map(|(y, xs)| xs.iter().map(move |x| (*x, y)))
    };
    match board {
        Board::Other | Board::Aside => {}
        Board::Card => {
            if card(pixels) != Some(true) {
                return out;
            }
            out.extend([button([6, 32, 152, 26], 12), button([162, 32, 152, 26], 12)]);
            // the comment on the card, or each of the white rows
            if like(pixels, &[(9, 100, [173, 231, 239]), (310, 100, [156, 227, 239])], 24) == 2 {
                out.push(button([20, 63, 284, 27], 13));
            } else {
                let white = |y: i32| y < 238 && (at(pixels, 16, y).iter().all(|&c| c > 238) || chosen(at(pixels, 16, y)));
                let mut y = 60;
                while y < 238 {
                    let from = y;
                    while white(y) {
                        y += 1;
                    }
                    if y - from >= 24 {
                        out.push(button([6, from, 308, y - from], 8));
                    }
                    y += 1;
                }
            }
            out.extend(tabs);
        }
        Board::Number => {
            let keys = [105, 132, 159, 186].into_iter().flat_map(|y| [103, 159, 216].map(|x| (x, y))).take(11);
            out.extend(keys.map(|(x, y)| button([x - 27, y - 12, 54, 24], 6)));
            out.extend([button([3, 209, 116, 29], 14), button([201, 209, 116, 29], 14)]);
        }
        Board::Coupons => {
            let card = |x, y| like(pixels, &[(x, y, [255, 247, 247])], 8) == 1;
            if card(20, 20) {
                // what it says, w/ one button if it's done
                let red = |x| { let [r, g, b] = at(pixels, x, 205); r > 190 && g < 90 && b < 80 };
                if red(100) && red(220) {
                    out.push(button([84, 192, 152, 28], 13));
                }
            } else if [(100, 45), (220, 45), (100, 140), (220, 140)].iter().filter(|&&(x, y)| card(x, y)).count() >= 3 {
                // (a ball on its corner says there's some to get)
                out.extend([button([88, 34, 144, 119], 10), button([3, 209, 116, 29], 14)]);
            }
        }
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
        Board::Post => {
            // a letter that can go is bright, the first free place of the other box takes it
            let bright = |(x, y): (i32, i32)| { let [r, g, b] = at(pixels, x - 14, y + 8); g > 225 && g.saturating_sub(b) > 40 && g.saturating_sub(r) > 40 };
            let free = |(x, y): (i32, i32)| { let [r, g, b] = at(pixels, x - 14, y - 11); (r > 200 && g > 200 && b < 165) || (r > 200 && g < 125 && b < 125) };
            let boxes = [places(CARRIED).collect::<Vec<_>>(), places(SENT).collect()];
            for (i, own) in boxes.iter().enumerate() {
                // (well inside, the rows along the top are a bag's tabs to others)
                let to = boxes[1 - i].iter().copied().find(|&place| free(place)).map(|(x, y)| (x as u16, y as u16 + 6));
                out.extend(own.iter().map(|&(x, y)| Target { to: to.filter(|_| bright((x, y))), ..button([x - 18, y - 18, 36, 36], 6) }));
            }
            out.extend([button([3, 209, 116, 29], 14), button([201, 209, 116, 29], 14)]);
        }
        Board::Date => out.extend([field(1, 88, 48), field(90, 85, 130), field(176, 143, 244), button([201, 209, 116, 29], 14)]),
        Board::Birthday => out.extend([field(68, 88, 116), field(163, 88, 204), button([102, 209, 116, 29], 14)]),
        Board::Time => out.extend([field(17, 91, 65), field(108, 89, 149), field(205, 96, 253), button([201, 209, 116, 29], 14), button([3, 209, 116, 29], 14)]),
        Board::Pockets => {
            out.extend(slots().map(|(x, y)| button([x - 19, y - 19, 38, 38], 19)));
            out.extend([button([26, 50, 66, 34], 16), button([112, 30, 96, 96], 48), button([214, 50, 100, 34], 16)]);
            out.extend(tabs);
        }
        Board::Choose => {
            out.extend(slots().map(|(x, y)| button([x - 19, y - 29, 38, 38], 19)));
            out.extend([button([3, 209, 116, 29], 14), button([201, 209, 116, 29], 14)]);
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
    // two buttons side by side under everything else are each other's neighbours
    let here = targets[pick];
    if let (0, 14, Way::Left | Way::Right) = (fields, here.radius, way) {
        return targets.iter().position(|t| t.radius == 14 && t.from[1] == here.from[1] && (t.from[0] > here.from[0]) == (way == Way::Right) && *t != here).unwrap_or(pick);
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
pub fn touch((x, y): (i32, i32), board: Board, above: bool) -> Option<(u16, u16)> {
    let (place, size) = place(board, above);
    let inside = (place[0]..place[2]).contains(&x) && (place[1]..place[3]).contains(&y);
    inside.then(|| (((x - place[0]) * 5 / size) as u16, ((y - place[1]) * 5 / size) as u16))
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
    /// something on its way under a finger: from where to where, and for how long
    taking: Option<([(u16, u16); 2], u32)>,
    /// something picked up, that goes along w/ the outline till it's let go
    carrying: Option<Carrying>,
}

struct Carrying {
    /// which of them it was on, and where that is
    own: usize,
    from: (u16, u16),
    at: (u16, u16),
    ran: u32,
    /// it's to be let go over there, and for how long the finger's been there
    leaving: Option<((u16, u16), u32)>,
}

/// how many pixels it goes along each frame at most
const FAST: i32 = 12;

/// a finger goes that fast: down for a while, over there and still again
const TAKES: [u32; 3] = [6, 20, 8];

impl Picker {
    /// something's under the finger, no button's for the title then
    pub fn carrying(&self) -> bool {
        self.carrying.is_some()
    }

    /// what's held as left, right, up, down, A, B, Y; where to tap comes back
    pub fn step(&mut self, board: Board, targets: &[Target], held: [bool; 7]) -> Option<(u16, u16)> {
        let held = held.iter().enumerate().fold(0u8, |all, (i, &on)| all | (on as u8) << i);
        if self.board != Some(board) {
            // what was held on the way in does nothing here
            (self.pick, self.before, self.tapping, self.taking, self.carrying) = (0, held, None, None, None);
            // the first that may go
            self.pick = targets.iter().position(|target| target.to.is_some()).unwrap_or(0);
            self.board = Some(board);
        }
        if let Some(([from, to], ran)) = &mut self.taking {
            let along = ran.saturating_sub(TAKES[0]).min(TAKES[1]) as i32;
            let on = |from: u16, to: u16| (from as i32 + (to as i32 - from as i32) * along / TAKES[1] as i32) as u16;
            let at = (on(from.0, to.0), on(from.1, to.1));
            *ran += 1;
            self.before = held;
            if *ran <= TAKES.iter().sum() {
                return Some(at);
            }
            self.taking = None;
            // on to the next of them, after the last to the button
            let carried = |i: &usize| *i < 10 && targets.get(*i).is_some_and(|target| target.to.is_some());
            if self.pick < 10 && !targets.is_empty() {
                self.pick = (self.pick + 1..10).chain(0..self.pick).find(carried).unwrap_or(targets.len() - 1);
            }
            return None;
        }
        if let Some(carrying) = &mut self.carrying {
            carrying.ran += 1;
            self.held_for = if held == self.before { self.held_for + 1 } else { 0 };
            let pressed = held & !self.before;
            self.before = held;
            let targets = &targets[..targets.len().min(PUTS)];
            let again = self.held_for >= AGAIN[0] && (self.held_for - AGAIN[0]) % AGAIN[1] == 0;
            if let (None, Some(target)) = (carrying.leaving, targets.get(self.pick)) {
                if pressed & 32 != 0 {
                    carrying.leaving = Some((NOWHERE, 0));
                    self.pick = carrying.own;
                } else if pressed & (16 | 64) != 0 {
                    // where it was: up again at once would be a tap
                    carrying.leaving = Some((if target.tap == carrying.from { NOWHERE } else { target.tap }, 0));
                } else if let Some(way) = [Way::Left, Way::Right, Way::Up, Way::Down].into_iter().enumerate().find(|(i, _)| pressed & 1 << i != 0 || again && held == 1 << i) {
                    self.pick = next(targets, self.pick, way.1);
                }
            }
            if carrying.ran > TAKES[0] {
                let to = carrying.leaving.map(|(to, _)| to).or(targets.get(self.pick).map(|target| target.tap)).unwrap_or(carrying.at);
                let (across, down) = (to.0 as i32 - carrying.at.0 as i32, to.1 as i32 - carrying.at.1 as i32);
                let steps = (across.abs().max(down.abs()) + FAST - 1) / FAST;
                if steps > 0 {
                    carrying.at = ((carrying.at.0 as i32 + across / steps) as u16, (carrying.at.1 as i32 + down / steps) as u16);
                } else if let Some((_, still)) = &mut carrying.leaving {
                    *still += 1;
                    if *still > TAKES[2] {
                        self.carrying = None;
                        return None;
                    }
                }
            }
            return Some(carrying.at);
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
            if let Some(to) = target.to {
                self.taking = Some(([target.tap, to], 0));
                return Some(target.tap);
            }
            return tap(target.tap, 16);
        }
        if let (true, Some(to)) = (pressed & 64 != 0, target.grab) {
            self.carrying = Some(Carrying { own: self.pick, from: target.tap, at: target.tap, ran: 0, leaving: None });
            self.pick = to;
            return Some(target.tap);
        }
        if pressed & 32 != 0 && board == Board::Time {
            return tap(targets[4].tap, 32);
        }
        None
    }

    pub fn leave(&mut self) {
        (self.board, self.tapping, self.taking, self.carrying) = (None, None, None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [bool; 7] = [false; 7];
    fn one(i: usize) -> [bool; 7] {
        std::array::from_fn(|n| n == i)
    }

    #[test]
    fn what_goes_aside_makes_room_for_walking() {
        let mut aside = Aside::default();
        assert!(!aside.step(false, true) && aside.step(true, false));
        // a pointer moved now and then isn't walking
        for _ in 0..5 {
            assert!((0..30).all(|_| aside.step(true, true)) && aside.step(true, false));
        }
        assert!(!(0..Aside::WALK).all(|_| aside.step(true, true)));
        // small till another kind of screen
        assert!(!aside.step(true, false) && !aside.step(false, false) && aside.step(true, false));
    }

    #[test]
    fn the_board_leaves_what_is_told_in_sight() {
        let mut away = Away::default();
        assert!(!away.step(false, true, true) && away.step(true, false, false) && away.step(true, false, false));
        // a button brings it back, the same row again puts it away
        assert!(!away.step(true, true, true) && !away.step(true, false, false) && !away.step(true, true, true));
        assert!((0..Away::AGAIN).any(|_| away.step(true, false, false)));
        assert!(!away.step(false, false, false) && !away.step(false, true, false));
    }

    #[test]
    fn a_finger_aside_is_one_on_the_second_screen() {
        assert_eq!(touch((696, 8), Board::Aside, false), Some((0, 0)));
        assert_eq!(touch((1271, 439), Board::Aside, true), Some((319, 239)));
        assert_eq!(touch((640, 200), Board::Aside, false), None);
    }

    #[test]
    fn coupons_to_get_dont_take_the_buttons_away() {
        // the machine's first screen, w/ and w/o the red ball that says so on a corner of its card
        for ball in [None, Some((225, 42)), Some((95, 42)), Some((225, 145))] {
            let pixels: Vec<u8> = (0..240).flat_map(|y: i32| (0..320).map(move |x: i32| (x, y))).flat_map(|(x, y)| match () {
                _ if ball.is_some_and(|(bx, by): (i32, i32)| (x - bx).pow(2) + (y - by).pow(2) < 14 * 14) => [230, 40, 40, 255],
                _ if (88..232).contains(&x) && (34..153).contains(&y) => [255, 247, 247, 255],
                _ if y > 190 => [66, 190, 49, 255],
                _ => [123, 219, 255, 255],
            }).collect();
            assert_eq!(find(&pixels), Some(Board::Coupons));
            assert_eq!(targets(Board::Coupons, &pixels).len(), 2, "{ball:?}");
        }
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
    fn the_belt_under_the_pockets_is_reached_and_left() {
        let mut targets = targets(Board::Pockets, &[0; 320 * 240 * 4]);
        let own = targets.len();
        targets.extend(crate::belt::targets().map(|one| Target { from: one.from, radius: one.radius, tap: one.tap, steps: None, to: None, grab: None }));
        // from every place of the pockets it's a few times down, and up again it's the pockets
        for from in 0..own {
            let mut at = from;
            for _ in 0..5 { at = next(&targets, at, Way::Down); }
            assert!(at >= own, "{from}: {at}");
            assert!(next(&targets, at, Way::Up) < own);
        }
        let mut at = own;
        for n in 1..6 { at = next(&targets, at, Way::Right); assert_eq!(at, own + n); }
        for n in (0..5).rev() { at = next(&targets, at, Way::Left); assert_eq!(at, own + n); }
        // what's carried isn't put there
        assert!(PUTS <= own);
    }

    /// Y, that many ways and then a button: where the finger went up
    fn carried(from: usize, ways: &[usize], last: usize) -> (u16, u16) {
        let mut targets = targets(Board::Pockets, &[0; 320 * 240 * 4]);
        let mut pockets = [super::super::pockets::EMPTY; 16];
        (pockets[0], pockets[3]) = (0x20D3, 0x2001);
        grabs(&mut targets, &pockets);
        let mut picker = Picker::default();
        picker.step(Board::Pockets, &targets, NONE);
        picker.pick = from;
        let mut at = picker.step(Board::Pockets, &targets, one(6)).unwrap();
        for &press in ways.iter().chain(&[last]) {
            for held in [NONE, one(press)] {
                let to = picker.step(Board::Pockets, &targets, held).unwrap();
                assert!(at.0.abs_diff(to.0).max(at.1.abs_diff(to.1)) as i32 <= FAST);
                at = to;
            }
        }
        for _ in 0..60 {
            match picker.step(Board::Pockets, &targets, one(last)) {
                Some(to) => at = to,
                None => break,
            }
        }
        if last == 5 { assert_eq!(picker.pick, from); }
        // what's still held does nothing more
        assert!(!picker.carrying() && picker.step(Board::Pockets, &targets, one(last)).is_none());
        at
    }

    #[test]
    fn whats_picked_up_is_put_where_its_let_go() {
        // bells are for the wallet unless they're taken elsewhere, the rest goes where it's taken
        assert_eq!(carried(0, &[], 6), (264, 67));
        assert_eq!(carried(0, &[], 4), (264, 67));
        assert_eq!(carried(0, &[], 5), NOWHERE);
        assert_eq!(carried(3, &[], 6), NOWHERE);
        assert_eq!(carried(3, &[3], 6), (286, 155));
        // not to the tabs above
        assert_eq!(carried(0, &[2, 2, 2], 6), (264, 67));
        // there's nothing to pick up in an empty one
        let mut targets = targets(Board::Pockets, &[0; 320 * 240 * 4]);
        grabs(&mut targets, &[super::super::pockets::EMPTY; 16]);
        let mut picker = Picker::default();
        picker.step(Board::Pockets, &targets, NONE);
        assert!(picker.step(Board::Pockets, &targets, one(6)).is_none() && !picker.carrying());
    }

    #[test]
    fn a_finger_is_on_the_same_wherever_the_board_is() {
        for (board, above) in [(Board::Pockets, false), (Board::Pockets, true), (Board::Aside, false)] {
            let ([left, top, right, bottom], _) = place(board, above);
            assert_eq!(touch((left, top), board, above), Some((0, 0)));
            assert_eq!(touch((right - 1, bottom - 1), board, above), Some((319, 239)));
            assert_eq!(touch((right, top), board, above), None);
        }
    }

    #[test]
    fn up_from_the_first_slot_is_the_letters() {
        let targets = targets(Board::Pockets, &[0; 320 * 240 * 4]);
        assert_eq!(targets[next(&targets, 0, Way::Up)].tap, (59, 67));
    }

    #[test]
    fn the_two_buttons_are_side_by_side() {
        let targets = targets(Board::Choose, &[0; 320 * 240 * 4]);
        assert_eq!((targets.len(), next(&targets, 16, Way::Right), next(&targets, 17, Way::Left), next(&targets, 16, Way::Left), next(&targets, 17, Way::Right)), (18, 17, 16, 16, 17));
        assert!(next(&targets, 16, Way::Up) < 16);
    }

    #[test]
    fn every_target_can_be_reached() {
        for board in [Board::Date, Board::Time, Board::Birthday, Board::Pockets, Board::Choose, Board::Letters, Board::Post, Board::Designs] {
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
