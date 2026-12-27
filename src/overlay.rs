//! prompts and answers of the second screen, cut out of it and laid over the top one

use super::board::{self, Board};

/// a box of the bottom screen and where it goes on the 1280x720 window, rows from the top
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    /// left, top, width and height in the bottom screen's pixels
    from: [i32; 4],
    /// the window's left and top
    to: [i32; 2],
    /// how big it goes, in fifths: 10 is twice the size
    size: i32,
    radius: i32,
    /// letters alone, painted w/o the box they'd come in
    text: bool,
}

/// what to do w/ a bottom screen that isn't shown whole
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub cuts: [Option<Cut>; 3],
    /// the screen is the town map, whose two buttons are picked w/ the D-pad
    pub map: bool,
    /// it goes over the scene nearly whole
    pub board: Option<Board>,
}

/// where to tap for the map's buttons, left and right
pub const MAP_TAPS: [(u16, u16); 2] = [(61, 223), (259, 223)];
/// their boxes on the bottom screen
const MAP_BUTTONS: [[i32; 4]; 2] = [[3, 209, 116, 29], [201, 209, 116, 29]];
/// the map screen goes at 80% of the whole screen's three times
const MAP: i32 = 12;

/// a box of the map screen, keeping its place about the screen's middle
fn placed(from: [i32; 4], radius: i32) -> Cut {
    let to = [640 + (from[0] - 160) * MAP / 5, 72 + sized(from[1], MAP)];
    Cut { from, to, size: MAP, radius, text: false }
}

/// the town map, by its wooden frame and the two buttons under it
fn map(pixels: &[u8]) -> Option<Found> {
    let wood = |[r, g, b]: [u8; 3]| r > 215 && (155..=208).contains(&g) && (60..=145).contains(&b);
    let framed = [(66, 60), (66, 140), (253, 60), (253, 140), (120, 19), (200, 19)].iter().filter(|&&(x, y)| wood(at(pixels, x, y))).count() >= 5;
    // a button turns orange under the finger, not both at once
    let teal = |[r, g, b]: [u8; 3]| r < 120 && g > 180 && b > 180;
    if !framed || !(teal(at(pixels, 60, 210)) || teal(at(pixels, 260, 210))) {
        return None;
    }
    let button = |i: usize| Some(placed(MAP_BUTTONS[i], 14));
    Some(Found { cuts: [Some(placed([65, 18, 192, 186], 2)), button(0), button(1)], map: true, board: None })
}

/// a place on the 1280x720 page as one on a window that many rows high. Neighbours stay neighbours
pub fn on(at: i32, tall: i32) -> i32 {
    (at * tall + 360).div_euclid(720)
}

/// a band around one of the map's buttons, as runs on the window like the letters'
pub fn ring(pick: usize, tall: i32) -> Vec<([i32; 4], [u8; 3])> {
    ring_around(MAP_BUTTONS[pick.min(1)], 14, tall)
}

/// same, around any box of a screen shown at that size
pub fn ring_around(from: [i32; 4], radius: i32, tall: i32) -> Vec<([i32; 4], [u8; 3])> {
    let (band, thin) = (on(8, tall), on(3, tall));
    let cut = placed(from, radius);
    let [left, top] = cut.to.map(|at| on(at, tall));
    let (width, height) = (on(cut.to[0] + sized(cut.from[2], MAP), tall) - left, on(cut.to[1] + sized(cut.from[3], MAP), tall) - top);
    let radius = on(sized(cut.radius, MAP), tall);
    // how far a row of a round box of this size starts from its left
    let inset = |row: i32, height: i32, radius: i32| {
        let down = radius - row.min(height - 1 - row);
        if down <= 0 {
            return 0;
        }
        let down = down as f32 - 0.5;
        radius - ((radius * radius) as f32 - down * down).max(0.0).sqrt().round() as i32
    };
    let mut out = Vec::new();
    for row in -band..height + band {
        // the outer third white, the rest orange, to stand off any background
        let edge = row < -band + thin || row >= height + band - thin;
        let outer = inset(row + band, height + 2 * band, radius + band) - band;
        let y = top + row;
        let mut run = |from: i32, to: i32, color: [u8; 3]| out.push(([left + from, y, left + to, y + 1], color));
        const WHITE: [u8; 3] = [255, 255, 255];
        const ORANGE: [u8; 3] = [255, 120, 0];
        if (0..height).contains(&row) {
            let inner = inset(row, height, radius);
            run(outer, outer + thin, WHITE);
            run(outer + thin, inner, ORANGE);
            run(width - inner, width - outer - thin, ORANGE);
            run(width - outer - thin, width - outer, WHITE);
        } else if edge {
            run(outer, width - outer, WHITE);
        } else {
            run(outer, outer + thin, WHITE);
            run(outer + thin, width - outer - thin, ORANGE);
            run(width - outer - thin, width - outer, WHITE);
        }
    }
    out
}

const SCALE: i32 = 2;
/// the boxes go smaller, their letters as big as the smaller balloon's
const BOX: i32 = 8;

fn sized(length: i32, size: i32) -> i32 {
    (length * size + 2) / 5
}

fn at(pixels: &[u8], x: i32, y: i32) -> [u8; 3] {
    let at = (y * 320 + x) as usize * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// left, top, right, bottom (all inside) and how many of the pixels `is` takes in some rows and columns
fn around(pixels: &[u8], columns: std::ops::Range<i32>, rows: std::ops::Range<i32>, is: impl Fn([u8; 3]) -> bool) -> Option<([i32; 4], i32)> {
    let (mut found, mut count) = ([320, 240, -1, -1], 0);
    for y in rows {
        for x in columns.clone() {
            if is(at(pixels, x, y)) {
                found = [found[0].min(x), found[1].min(y), found[2].max(x), found[3].max(y)];
                count += 1;
            }
        }
    }
    (count > 0).then_some((found, count))
}

/// the yellow check behind the dialogs
fn check([r, g, b]: [u8; 3]) -> bool {
    r >= 232 && (180..=245).contains(&g) && (90..=205).contains(&b) && r >= g && (25..=115).contains(&g.saturating_sub(b))
}

/// where the walking map is on the bottom screen, w/o what's around it: the town's, w/ the list beside it, or the street's
pub fn chart(pixels: &[u8]) -> Option<[i32; 4]> {
    if pixels.len() < 320 * 240 * 4 {
        return None;
    }
    let wood = |[r, g, b]: [u8; 3]| r > 215 && (155..=208).contains(&g) && (60..=145).contains(&b);
    // a sign w/ a place's name or the title's pointer may hide some of it
    let framed = |points: [(i32, i32); 8]| points.iter().filter(|&&(x, y)| wood(at(pixels, x, y))).count() >= 6;
    let tab = |x: i32| [60, 180, 200].iter().filter(|&&y| { let [r, g, b] = at(pixels, x, y); r > 230 && (140..=200).contains(&g) && b < 60 }).count() >= 2;
    if tab(262) && framed([(66, 60), (66, 90), (66, 150), (66, 200), (100, 28), (150, 28), (200, 28), (230, 28)]) {
        return Some([65, 27, 190, 184]);
    }
    if tab(308) && framed([(3, 60), (3, 90), (3, 150), (3, 200), (40, 28), (90, 28), (140, 28), (170, 28)]) {
        return Some([2, 27, 299, 184]);
    }
    let street = [(1, 60), (1, 90), (1, 120), (1, 150), (1, 180), (317, 60), (317, 90), (317, 150)];
    (framed(street) && framed([(20, 40), (60, 40), (100, 40), (130, 40), (190, 40), (230, 40), (270, 40), (300, 40)])).then_some([0, 39, 320, 167])
}

/// where a map goes on the window
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// down in the right corner, while walking
    Low,
    /// the same on a TV, where the window's many times as large
    Least,
    /// large in the middle
    Middle,
}

/// a map of the title's on the window
pub fn chart_cut(from: [i32; 4], place: Place) -> Cut {
    // as big as goes in 1240x700, or small enough to walk w/ it on: the same w/ the list beside it and w/o
    let size = match place {
        Place::Middle => (1240 * 5 / from[2]).min(700 * 5 / from[3]),
        Place::Low => 6,
        Place::Least => 5,
    };
    let (width, height) = (sized(from[2], size), sized(from[3], size));
    let to = match place {
        Place::Middle => [640 - width / 2, 360 - height / 2],
        Place::Low | Place::Least => [1280 - 20 - width, 720 - 20 - height],
    };
    Cut { from, to, size, radius: 4, text: false }
}

/// a box of answers w/ anything behind it, by the yellow line inside its cream edge
fn answers_over(pixels: &[u8]) -> Option<Cut> {
    let line = |[r, g, b]: [u8; 3]| r >= 250 && (228..=242).contains(&g) && (96..=118).contains(&b);
    let ([left, top, right, bottom], _) = around(pixels, 0..320, 0..240, line)?;
    let (width, height) = (right - left + 1, bottom - top + 1);
    if width < 60 || height < 36 || left < 6 || top < 6 || right > 313 || bottom > 233 {
        return None;
    }
    // the line and its edge go all the way around, its corners apart
    let cream = |[r, g, b]: [u8; 3]| r >= 250 && g >= 250 && (215..=245).contains(&b);
    let (mut good, mut all) = (0, 0);
    let mut look = |x: i32, y: i32, out: (i32, i32)| {
        all += 1;
        good += ((0..4).any(|n| line(at(pixels, x - out.0 * n, y - out.1 * n))) && (2..6).any(|n| cream(at(pixels, x + out.0 * n, y + out.1 * n)))) as i32;
    };
    (left + 30..right - 30).step_by(3).for_each(|x| { look(x, top, (0, -1)); look(x, bottom, (0, 1)) });
    (top + 26..bottom - 26).step_by(3).for_each(|y| { look(left, y, (-1, 0)); look(right, y, (1, 0)) });
    if all == 0 || good * 10 < all * 9 {
        return None;
    }
    let (left, top) = (left - 6, top - 6);
    let (width, height) = (right + 7 - left, bottom + 7 - top);
    Some(Cut { from: [left, top, width, height], to: [1250 - sized(width, BOX), (440 - sized(height, BOX)).max(0)], size: BOX, radius: 30, text: false })
}

/// the dark box of answers, on an otherwise empty screen
fn answers(pixels: &[u8]) -> Option<Cut> {
    let ([left, top, right, bottom], count) = around(pixels, 0..320, 0..240, |[r, g, b]| (r as u32 + g as u32 + b as u32) < 230)?;
    let (width, height) = (right - left + 1, bottom - top + 1);
    if count < 2000 || width > 316 || height > 170 || count * 10 < width * height * 6 {
        return None;
    }
    let (left, top) = ((left - 12).max(0), (top - 11).max(0));
    let (right, bottom) = ((right + 14).min(320), (bottom + 12).min(240));
    // (the box's tail goes over its top and its shadow past its right and its bottom)
    let alone = (1..240).step_by(3).flat_map(|y| (1..320).step_by(3).map(move |x| (x, y)))
        .filter(|&(x, y)| !((left - 4..right + 11).contains(&x) && (top - 10..bottom + 11).contains(&y)) && !check(at(pixels, x, y))).count() <= 20;
    // to the right, above the dialog's balloon
    let (width, height) = (right - left, bottom - top);
    alone.then(|| Cut { from: [left, top, width, height], to: [1250 - sized(width, BOX), (440 - sized(height, BOX)).max(0)], size: BOX, radius: 30, text: false })
}

/// the cream box the title screen asks what to do w/
fn choice(pixels: &[u8]) -> Option<Cut> {
    let cream = |[r, g, b]: [u8; 3]| r >= 250 && (236..=252).contains(&g) && (170..=205).contains(&b);
    let ([left, top, right, bottom], count) = around(pixels, 0..320, 0..240, cream)?;
    let (width, height) = (right - left + 1, bottom - top + 1);
    if count < 4000 || width > 260 || height > 180 || count * 10 < width * height * 6 {
        return None;
    }
    let [r, g, b] = at(pixels, (left + right) / 2, top + 3);
    if !(r < 180 && g > 170 && b > 170) {
        return None;
    }
    let (width, height) = (right + 1 - left, bottom + 1 - top);
    Some(Cut { from: [left, top, width, height], to: [640 - sized(width, BOX) / 2, 700 - sized(height, BOX)], size: BOX, radius: 22, text: false })
}

/// the title screen, by its copyright line, which has nothing on it but the prompt
fn title(pixels: &[u8]) -> Option<Found> {
    let ink = |[r, g, b]: [u8; 3]| r < 140 && g < 130 && b < 100;
    let ([left, top, right, bottom], count) = around(pixels, 60..260, 180..196, ink)?;
    let near = |a: i32, b: i32| (a - b).abs() <= 2;
    if !(near(left, 85) && near(right, 233) && near(top, 182) && near(bottom, 191) && (270..=345).contains(&count)) {
        return None;
    }
    let asks = around(pixels, 110..210, 108..134, ink).is_some_and(|(_, count)| (40..600).contains(&count));
    Some(Found { cuts: [asks.then_some(Cut { from: [116, 107, 88, 27], to: [640 - 88, 600], size: 10, radius: 0, text: true }), None, None], map: false, board: None })
}

pub fn find(pixels: &[u8]) -> Option<Found> {
    if pixels.len() < 320 * 240 * 4 {
        return None;
    }
    let whole = |board| Found { cuts: [None; 3], map: false, board: Some(board) };
    title(pixels).or_else(|| map(pixels)).or_else(|| board::find(pixels).map(whole)).or_else(|| answers(pixels).or_else(|| choice(pixels)).or_else(|| answers_over(pixels)).map(|cut| Found { cuts: [Some(cut), None, None], map: false, board: None }))
}

impl Found {
    /// a map of the title's, as it's to be shown
    pub fn chart(from: [i32; 4], place: Place) -> Found {
        Found { cuts: [Some(chart_cut(from, place)), None, None], map: false, board: None }
    }
}

impl Cut {
    /// the rectangles that make it up w/ round corners: left, top, right, bottom on the bottom screen and on the window
    pub fn blits(&self) -> Vec<([i32; 4], [i32; 4])> {
        if self.text {
            return Vec::new();
        }
        let [x, y, width, height] = self.from;
        let radius = self.radius.min(width / 2).min(height / 2);
        let strip = |first: i32, last: i32, inset: i32| {
            let from = [x + inset, y + first, x + width - inset, y + last];
            let [left, top] = self.to;
            let size = self.size;
            (from, [left + sized(inset, size), top + sized(first, size), left + sized(width - inset, size), top + sized(last, size)])
        };
        let mut out = vec![strip(radius, height - radius, 0)];
        for row in 0..radius {
            let across = (radius - row) as f32 - 0.5;
            let inset = radius - ((radius * radius) as f32 - across * across).max(0.0).sqrt().round() as i32;
            out.push(strip(row, row + 1, inset));
            out.push(strip(height - row - 1, height - row, inset));
        }
        out
    }

    /// the letters w/ a cream edge around them, as runs of one color on the window: left, top, right, bottom
    pub fn paint(&self, pixels: &[u8], tall: i32) -> Vec<([i32; 4], [u8; 3])> {
        if !self.text {
            return Vec::new();
        }
        // three pixels to one at 1080 rows, two at 720
        let (edge, scale) = (on(4, tall), on(SCALE, tall));
        const CREAM: [u8; 3] = [255, 247, 205];
        const INK: [u8; 3] = [112, 68, 28];
        let [x, y, width, height] = self.from;
        // how much ink each pixel has, the lattice behind is all lighter than 165
        let ink = |across: i32, down: i32| -> f32 {
            let [r, g, b] = at(pixels, x + across.clamp(0, width - 1), y + down.clamp(0, height - 1));
            let light = (r as f32 * 3.0 + g as f32 * 6.0 + b as f32) / 10.0;
            ((165.0 - light) / 70.0).clamp(0.0, 1.0)
        };
        let (wide, high) = (width * scale + 2 * edge, height * scale + 2 * edge);
        // at the window's size, smoothed, in four steps
        let mut letters = vec![0u8; (wide * high) as usize];
        for row in 0..height * scale {
            for column in 0..width * scale {
                let (u, v) = ((column as f32 + 0.5) / scale as f32 - 0.5, (row as f32 + 0.5) / scale as f32 - 0.5);
                let (left, top) = (u.floor() as i32, v.floor() as i32);
                let (s, t) = (u - left as f32, v - top as f32);
                let amount = (ink(left, top) * (1.0 - s) + ink(left + 1, top) * s) * (1.0 - t) + (ink(left, top + 1) * (1.0 - s) + ink(left + 1, top + 1) * s) * t;
                letters[((row + edge) * wide + column + edge) as usize] = (amount * 4.0).round() as u8;
            }
        }
        let mut shade = vec![None::<u8>; letters.len()];
        for row in 0..high {
            for column in 0..wide {
                let level = letters[(row * wide + column) as usize];
                if level < 2 {
                    continue;
                }
                for down in -edge..=edge {
                    for across in -edge..=edge {
                        let (near_x, near_y) = (column + across, row + down);
                        if across * across + down * down <= edge * edge + 1 && (0..wide).contains(&near_x) && (0..high).contains(&near_y) {
                            shade[(near_y * wide + near_x) as usize].get_or_insert(0);
                        }
                    }
                }
                shade[(row * wide + column) as usize] = Some(level);
            }
        }
        let [left, top] = self.to.map(|at| on(at, tall) - edge);
        let mut out = Vec::new();
        for row in 0..high {
            let line = &shade[(row * wide) as usize..][..wide as usize];
            let mut from = 0;
            for column in 1..=wide {
                if column < wide && line[column as usize] == line[from as usize] {
                    continue;
                }
                if let Some(level) = line[from as usize] {
                    let color = std::array::from_fn(|i| (CREAM[i] as i32 + (INK[i] as i32 - CREAM[i] as i32) * level as i32 / 4) as u8);
                    out.push(([left + from, top + row, left + column, top + row + 1], color));
                }
                from = column;
            }
        }
        out
    }

    /// where on the bottom screen a finger on the window lands, none when it's off the box
    pub fn touch(&self, (x, y): (i32, i32)) -> Option<(u16, u16)> {
        let [left, top, width, height] = self.from;
        let (across, down) = (x - self.to[0], y - self.to[1]);
        let inside = (0..sized(width, self.size)).contains(&across) && (0..sized(height, self.size)).contains(&down);
        inside.then(|| ((left + across * 5 / self.size) as u16, (top + down * 5 / self.size) as u16))
    }
}

/// mostly the yellow check: a dialog's screen, where something is likely about to come up
pub fn waiting(pixels: &[u8]) -> bool {
    let (mut checked, mut all) = (0, 0);
    for y in (1..240).step_by(6) {
        for x in (1..320).step_by(6) {
            all += 1;
            checked += check(at(pixels, x, y)) as u32;
        }
    }
    checked * 2 > all || board::coming(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every captured screen and what gets taken from it
    #[test]
    fn what_is_cut_from_each_screen() {
        let Ok(list) = std::env::var("SCREENS") else { return };
        for path in list.split_whitespace() {
            let data = std::fs::read(path).unwrap();
            if let Some(from) = chart(&data[400 * 240 * 4..]) {
                println!("{path}: raw: chart {from:?}");
            }
            if let Some(found) = find(&data[400 * 240 * 4..]) {
                println!("{path}: map {} {:?} alvos {:?} {:?}", found.map, found.board, found.board.map(|b| board::targets(b, &data[400 * 240 * 4..]).len()), found.cuts);
                // what the window would look like, the top screen stretched over it
                if std::env::var_os("PREVIEW").is_some() {
                    let bottom = &data[400 * 240 * 4..];
                    let mut window: Vec<u8> = (0..720).flat_map(|y| (0..1280).map(move |x| (x, y))).flat_map(|(x, y)| {
                        let at = (y * 240 / 720 * 400 + x * 400 / 1280) * 4;
                        [data[at], data[at + 1], data[at + 2]]
                    }).collect();
                    if found.map {
                        window.iter_mut().for_each(|c| *c = (*c as u32 * 55 / 100) as u8);
                    }
                    for (from, to) in found.cuts.iter().flatten().flat_map(|cut| cut.blits()) {
                        for y in to[1]..to[3] {
                            for x in to[0]..to[2] {
                                let u = from[0] + (x - to[0]) * (from[2] - from[0]) / (to[2] - to[0]);
                                let v = from[1] + (y - to[1]) * (from[3] - from[1]) / (to[3] - to[1]);
                                let at = ((v * 320 + u) * 4) as usize;
                                window[((y * 1280 + x) * 3) as usize..][..3].copy_from_slice(&bottom[at..at + 3]);
                            }
                        }
                    }
                    let mut rings = Vec::new();
                    if let Some(board) = found.board {
                        window.iter_mut().for_each(|c| *c = (*c as u32 * 55 / 100) as u8);
                        let cut = board::cut_out(board, bottom);
                        let [x0, y0, x1, y1] = board::PLACE;
                        for y in y0..y1 {
                            for x in x0..x1 {
                                // as GL_LINEAR has it
                                let (u, v) = ((x - x0) as f32 / 2.4 - 0.29, (y - y0) as f32 / 2.4 - 0.29);
                                let (s, t) = (u - u.floor(), v - v.floor());
                                let texel = |i: i32, j: i32, c: usize| cut[(((v.floor() as i32 + j).clamp(0, 239) * 320 + (u.floor() as i32 + i).clamp(0, 319)) * 4) as usize + c] as f32;
                                let mix = |c| (texel(0, 0, c) * (1.0 - s) + texel(1, 0, c) * s) * (1.0 - t) + (texel(0, 1, c) * (1.0 - s) + texel(1, 1, c) * s) * t;
                                let alpha = mix(3) / 255.0;
                                for c in 0..3 {
                                    let out = &mut window[((y * 1280 + x) * 3) as usize + c];
                                    *out = (*out as f32 * (1.0 - alpha) + mix(c)) as u8;
                                }
                            }
                        }
                        let pick = std::env::var("PICK").ok().and_then(|p| p.parse().ok()).unwrap_or(0usize);
                        rings = board::targets(board, bottom).get(pick).map(|t| ring_around(t.from, t.radius, 720)).unwrap_or_default();
                    }
                    let runs = found.cuts.iter().flatten().flat_map(|cut| cut.paint(bottom, 720)).chain(found.map.then(|| ring(1, 720)).into_iter().flatten()).chain(rings);
                    for ([left, top, right, low], color) in runs {
                        for y in top.max(0)..low.min(720) {
                            for x in left.max(0)..right.min(1280) {
                                window[((y * 1280 + x) * 3) as usize..][..3].copy_from_slice(&color);
                            }
                        }
                    }
                    std::fs::write(format!("{path}.win"), window).unwrap();
                }
            }
        }
    }
}
