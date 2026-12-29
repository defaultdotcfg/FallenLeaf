//! a picture the size of the window, drawn w/o the GPU: the menu b4 the game comes up on it
use ab_glyph::{Font, FontRef, ScaleFont};
use std::collections::HashMap;

pub const WIDTH: i32 = 1280;
pub const HEIGHT: i32 = 720;

/// 0xRRGGBB
pub type Colour = u32;
/// left, top, width, height
pub type Rect = [i32; 4];

pub fn inside([left, top, width, height]: Rect, (x, y): (i32, i32)) -> bool {
    (left..left + width).contains(&x) && (top..top + height).contains(&y)
}

struct Glyph {
    left: i32,
    top: i32,
    width: i32,
    cover: Vec<u8>,
}

#[cfg(test)]
thread_local!(/// what was written, for the tests, and from where to where
pub static SAID: std::cell::RefCell<Vec<(String, i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) });

pub struct Canvas {
    /// pixels in two units: all that's drawn is told on a 1280x720 page, whatever the window's size
    unit: i32,
    /// RGBA, the first row on top
    pub pixels: Vec<u8>,
    /// the rows that may be drawn on, from and up to
    pub clip: (i32, i32),
    font: FontRef<'static>,
    glyphs: HashMap<(char, u32), Option<Glyph>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

impl Canvas {
    pub fn new(font: &'static [u8]) -> Result<Canvas, String> {
        let font = FontRef::try_from_slice(font).map_err(|error| format!("fonte: {error}"))?;
        #[allow(unused_mut)]
        let mut canvas = Canvas { unit: 2, pixels: vec![255; (WIDTH * HEIGHT * 4) as usize], clip: (0, HEIGHT), font, glyphs: HashMap::new() };
        #[cfg(test)]
        canvas.fit(std::env::var("TALL").map_or(HEIGHT, |tall| tall.parse().unwrap()));
        Ok(canvas)
    }

    /// for a window that many rows high, 720 or 1080
    pub fn fit(&mut self, tall: i32) {
        let unit = if tall > HEIGHT { 3 } else { 2 };
        if unit != std::mem::replace(&mut self.unit, unit) {
            self.pixels = vec![255; (self.on(WIDTH) * self.on(HEIGHT) * 4) as usize];
            self.glyphs.clear();
        }
    }

    /// a place on the page as one on the window
    fn on(&self, at: i32) -> i32 {
        (at * self.unit).div_euclid(2)
    }

    fn times(&self) -> f32 {
        self.unit as f32 / 2.0
    }

    /// neighbours on the page are neighbours on the window
    fn spot(&self, [left, top, width, height]: Rect) -> Rect {
        let (x, y) = (self.on(left), self.on(top));
        [x, y, self.on(left + width) - x, self.on(top + height) - y]
    }

    /// `cover` out of 255 of a colour over what's there
    fn blend(&mut self, x: i32, y: i32, colour: Colour, cover: u32) {
        if cover == 0 || !(0..self.on(WIDTH)).contains(&x) || !(self.on(self.clip.0)..self.on(self.clip.1)).contains(&y) {
            return;
        }
        let at = ((y * self.on(WIDTH) + x) * 4) as usize;
        if cover == 255 {
            self.pixels[at..at + 3].copy_from_slice(&[(colour >> 16) as u8, (colour >> 8) as u8, colour as u8]);
            return;
        }
        for (i, shift) in [16, 8, 0].into_iter().enumerate() {
            let (new, old) = (colour >> shift & 255, self.pixels[at + i] as u32);
            self.pixels[at + i] = ((new * cover + old * (255 - cover) + 127) / 255) as u8;
        }
    }

    /// a soft check, like the title's own
    pub fn check(&mut self, one: Colour, other: Colour) {
        let (wide, square) = (self.on(WIDTH), self.on(40));
        let row = |odd: bool| -> Vec<u8> {
            (0..wide).flat_map(|x| { let c = if (x / square % 2 == 1) != odd { one } else { other }; [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255] }).collect()
        };
        let rows = [row(false), row(true)];
        for (y, line) in self.pixels.chunks_exact_mut((wide * 4) as usize).enumerate() {
            line.copy_from_slice(&rows[y / square as usize % 2]);
        }
    }

    /// how much of a pixel a box w/ round corners covers, out of 255
    fn corner([left, top, width, height]: Rect, radius: i32, x: i32, y: i32) -> u32 {
        let away = |at: i32, from: i32, size: i32| (from + radius - at).max(at - (from + size - 1 - radius)).max(0) as f32;
        let (dx, dy) = (away(x, left, width), away(y, top, height));
        if dx == 0.0 || dy == 0.0 {
            return 255;
        }
        ((radius as f32 + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0) * 255.0) as u32
    }

    /// `opaque` out of 255
    pub fn fill(&mut self, rect: Rect, radius: i32, colour: Colour, opaque: u32) {
        let (rect, radius) = (self.spot(rect), self.on(radius));
        let [left, top, width, height] = rect;
        for y in top.max(0)..(top + height).min(self.on(HEIGHT)) {
            for x in left.max(0)..(left + width).min(self.on(WIDTH)) {
                self.blend(x, y, colour, Self::corner(rect, radius, x, y) * opaque / 255);
            }
        }
    }

    /// a triangle that points right, its tip `size` past x
    pub fn arrow(&mut self, x: i32, y: i32, size: i32, colour: Colour) {
        let (x, y, size) = (self.on(x), self.on(y), self.on(size));
        for down in -size..=size {
            let end = (size - down.abs()) as f32 * 1.1;
            for right in 0..=end as i32 {
                self.blend(x + right, y + down, colour, ((end - right as f32).clamp(0.0, 1.0) * 255.0) as u32);
            }
        }
    }

    /// a ring round a middle
    fn ring(&mut self, x: f32, y: f32, radius: f32, thick: f32, colour: Colour) {
        let far = (radius + thick) as i32 + 1;
        for down in y as i32 - far..=y as i32 + far {
            for right in x as i32 - far..=x as i32 + far {
                let off = ((right as f32 - x).hypot(down as f32 - y) - radius).abs();
                self.blend(right, down, colour, ((thick / 2.0 + 0.5 - off).clamp(0.0, 1.0) * 255.0) as u32);
            }
        }
    }

    /// a line w/ round ends
    fn stroke(&mut self, from: (f32, f32), to: (f32, f32), thick: f32, colour: Colour) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let whole = dx * dx + dy * dy;
        for y in (from.1.min(to.1) - thick) as i32..=(from.1.max(to.1) + thick) as i32 {
            for x in (from.0.min(to.0) - thick) as i32..=(from.0.max(to.0) + thick) as i32 {
                let (px, py) = (x as f32 - from.0, y as f32 - from.1);
                let along = ((px * dx + py * dy) / whole).clamp(0.0, 1.0);
                let off = (px - dx * along).hypot(py - dy * along);
                self.blend(x, y, colour, ((thick / 2.0 + 0.5 - off).clamp(0.0, 1.0) * 255.0) as u32);
            }
        }
    }

    /// the sign of a woman or a man (the console's font hasn't got them for sure), about `size` high round a middle
    pub fn sign(&mut self, woman: bool, x: i32, y: i32, size: i32, colour: Colour) {
        let (x, y, size) = (x as f32 * self.times(), y as f32 * self.times(), size as f32 * self.times());
        let (radius, thick) = (size * 0.27, size * 0.13);
        if woman {
            let middle = y - size * 0.17;
            self.ring(x, middle, radius, thick, colour);
            self.stroke((x, middle + radius), (x, y + size * 0.46), thick, colour);
            self.stroke((x - size * 0.17, y + size * 0.29), (x + size * 0.17, y + size * 0.29), thick, colour);
        } else {
            let (left, low) = (x - size * 0.11, y + size * 0.11);
            let tip = (x + size * 0.38, y - size * 0.38);
            self.ring(left, low, radius, thick, colour);
            self.stroke((left + radius * 0.71, low - radius * 0.71), tip, thick, colour);
            self.stroke((tip.0 - size * 0.27, tip.1), tip, thick, colour);
            self.stroke((tip.0, tip.1 + size * 0.27), tip, thick, colour);
        }
    }

    /// a box w/ an edge of another colour around it
    pub fn framed(&mut self, rect: Rect, radius: i32, colour: Colour, edge: Colour, thick: i32) {
        let [left, top, width, height] = rect;
        self.fill([left - thick, top - thick, width + thick * 2, height + thick * 2], radius + thick, edge, 255);
        self.fill(rect, radius, colour, 255);
    }

    /// what the font has of it: the console's may lack some of the signs
    fn drawable<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        let lacks = |letter: char| self.font.glyph_id(letter).0 == 0;
        if !text.chars().any(lacks) {
            return text.into();
        }
        let other = |letter| match letter { '‹' => "<", '›' => ">", '…' => "...", '←' => "<", '→' => ">", '▼' => "v", _ => "?" };
        text.chars().map(|letter| if lacks(letter) { other(letter).to_owned() } else { letter.to_string() }).collect::<String>().into()
    }

    fn glyph(&mut self, letter: char, size: u32) -> &Option<Glyph> {
        let (font, times) = (&self.font, self.times());
        self.glyphs.entry((letter, size)).or_insert_with(|| {
            let glyph = font.glyph_id(letter).with_scale(size as f32 * times);
            let outline = font.outline_glyph(glyph)?;
            let bounds = outline.px_bounds();
            let (width, height) = (bounds.width().ceil() as i32, bounds.height().ceil() as i32);
            let mut cover = vec![0; (width * height) as usize];
            outline.draw(|x, y, part| {
                if let Some(at) = cover.get_mut((y as i32 * width + x as i32) as usize) {
                    *at = (part.clamp(0.0, 1.0) * 255.0) as u8;
                }
            });
            Some(Glyph { left: bounds.min.x as i32, top: bounds.min.y as i32, width, cover })
        })
    }

    pub fn length(&self, text: &str, size: u32) -> i32 {
        self.span(text, size as f32)
    }

    fn span(&self, text: &str, size: f32) -> i32 {
        let font = self.font.as_scaled(size);
        self.drawable(text).chars().map(|letter| font.h_advance(font.glyph_id(letter))).sum::<f32>().ceil() as i32
    }

    /// one line, `y` its middle
    pub fn text(&mut self, text: &str, x: i32, y: i32, size: u32, colour: Colour, side: Side) {
        #[cfg(test)]
        {
            let long = self.length(text, size);
            let from = match side { Side::Left => x, Side::Middle => x - long / 2, Side::Right => x - long };
            SAID.with_borrow_mut(|all| all.push((text.to_owned(), from, from + long)));
        }
        let text = &*self.drawable(text).into_owned();
        let start = match side {
            Side::Left => self.on(x),
            Side::Middle => self.on(x) - self.span(text, size as f32 * self.times()) / 2,
            Side::Right => self.on(x) - self.span(text, size as f32 * self.times()),
        };
        let y = self.on(y);
        let scaled = self.font.as_scaled(size as f32 * self.times());
        // by the capitals' middle, the whole line's looks low
        let base = y + (scaled.ascent() * 0.36) as i32;
        let steps: Vec<f32> = text.chars().map(|letter| scaled.h_advance(scaled.glyph_id(letter))).collect();
        let mut at = start as f32;
        for (letter, step) in text.chars().zip(steps) {
            if let Some(Glyph { left, top, width, cover }) = self.glyph(letter, size) {
                let (left, top, width, cover) = (*left, *top, *width, cover.clone());
                for (i, part) in cover.into_iter().enumerate() {
                    let i = i as i32;
                    self.blend(at.round() as i32 + left + i % width.max(1), base + top + i / width.max(1), colour, part as u32);
                }
            }
            at += step;
        }
    }

    /// a line of text on a dark plate w/ round ends, by itself: its pixels, their colours multiplied by how much they cover,
    /// and its size on the window. What was drawn here b4 is lost
    pub fn plate(&mut self, text: &str) -> (Vec<u8>, i32, i32) {
        const SIZE: u32 = 28;
        const HIGH: i32 = 58;
        const OPAQUE: u32 = 236;
        let text = self.fitted(text, SIZE, 1100);
        let page = [0, 0, self.length(&text, SIZE) + 60, HIGH];
        self.clip = (0, HEIGHT);
        self.fill(page, 0, 0x3A2A1E, 255);
        self.text(&text, page[2] / 2, HIGH / 2, SIZE, 0xFFF9E8, Side::Middle);
        self.cut(page, HIGH / 2, OPAQUE)
    }

    /// that much of the page's upper left as a picture of its own, w/ round corners. Its colours are multiplied by the alpha
    pub fn cut(&self, page: Rect, radius: i32, opaque: u32) -> (Vec<u8>, i32, i32) {
        let (rect, wide, radius) = (self.spot(page), self.on(WIDTH), self.on(radius));
        let mut out = Vec::with_capacity((rect[2] * rect[3] * 4) as usize);
        for y in 0..rect[3] {
            for x in 0..rect[2] {
                let cover = Self::corner(rect, radius, x, y) * opaque / 255;
                let at = ((y * wide + x) * 4) as usize;
                out.extend(self.pixels[at..at + 3].iter().map(|&c| (c as u32 * cover / 255) as u8));
                out.push(cover as u8);
            }
        }
        (out, rect[2], rect[3])
    }

    /// cut w/ an ellipsis if it's longer than that
    pub fn fitted(&self, text: &str, size: u32, most: i32) -> String {
        if self.length(text, size) <= most {
            return text.to_owned();
        }
        let mut cut: String = text.to_owned();
        while cut.pop().is_some() && self.length(&format!("{cut}…"), size) > most {}
        format!("{}…", cut.trim_end())
    }

    /// broken into lines no longer than that
    pub fn lines(&self, text: &str, size: u32, most: i32) -> Vec<String> {
        #[cfg(test)]
        SAID.with_borrow_mut(|all| all.push((text.to_owned(), 0, 0)));
        let mut lines = Vec::new();
        for part in text.lines() {
            let mut line = String::new();
            for word in part.split(' ') {
                let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                if self.length(&longer, size) > most && !line.is_empty() {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// a 16x16 RGBA picture about its middle, that many times as large and turned to the left by so many degrees
    pub fn stamp(&mut self, pixels: &[u8], (x, y): (i32, i32), times: i32, turned: i32) {
        const SIDE: i32 = 16;
        const FINE: i32 = 3;
        let (sin, cos) = (turned as f32).to_radians().sin_cos();
        let half = self.on(if turned % 90 == 0 { SIDE * times / 2 } else { SIDE * times * 3 / 4 });
        let (x, y, times) = (self.on(x), self.on(y), times as f32 * self.times());
        for down in -half..half {
            for across in -half..half {
                let mut sum = [0u32; 4];
                for n in 0..FINE * FINE {
                    let of = |at: i32, n: i32| (at as f32 + (n as f32 + 0.5) / FINE as f32) / times;
                    let (u, v) = (of(across, n % FINE), of(down, n / FINE));
                    let (u, v) = ((u * cos - v * sin + 8.0).floor() as i32, (u * sin + v * cos + 8.0).floor() as i32);
                    if (0..SIDE).contains(&u) && (0..SIDE).contains(&v) {
                        let pixel = &pixels[((v * SIDE + u) * 4) as usize..][..4];
                        (0..3).for_each(|i| sum[i] += pixel[i] as u32 * pixel[3] as u32);
                        sum[3] += pixel[3] as u32;
                    }
                }
                if sum[3] > 0 {
                    let colour = (0..3).fold(0, |all, i| all << 8 | sum[i] / sum[3]);
                    self.blend(x + across, y + down, colour, sum[3] / (FINE * FINE) as u32);
                }
            }
        }
    }

    /// a square RGBA picture that has nothing in places, as large as the box
    pub fn cutout(&mut self, pixels: &[u8], side: i32, rect: Rect) {
        let [left, top, width, height] = self.spot(rect);
        if side < 1 || width < 1 || height < 1 || pixels.len() < (side * side * 4) as usize {
            return;
        }
        let place = |i: i32, size: i32| {
            let at = ((i * 2 + 1) * side * 128 / size - 128).clamp(0, (side - 1) * 256);
            (at >> 8, ((at >> 8) + 1).min(side - 1), (at & 255) as u32)
        };
        for y in 0..height {
            let (y0, y1, fy) = place(y, height);
            for x in 0..width {
                let (x0, x1, fx) = place(x, width);
                let mut sum = [0u32; 4];
                for (x, y, share) in [(x0, y0, (256 - fx) * (256 - fy)), (x1, y0, fx * (256 - fy)), (x0, y1, (256 - fx) * fy), (x1, y1, fx * fy)] {
                    let pixel = &pixels[((y * side + x) * 4) as usize..][..4];
                    // what can't be seen has no say in the colour
                    let seen = (share >> 8) * pixel[3] as u32;
                    (0..3).for_each(|i| sum[i] += seen * pixel[i] as u32 >> 8);
                    sum[3] += seen;
                }
                if sum[3] > 255 {
                    let colour = (0..3).fold(0, |all, i| all << 8 | (sum[i] / (sum[3] >> 8)).min(255));
                    self.blend(left + x, top + y, colour, sum[3] >> 8);
                }
            }
        }
    }

    /// an RGBA picture as large as the box, w/ round corners
    pub fn picture(&mut self, pixels: &[u8], (wide, high): (i32, i32), rect: Rect, radius: i32) {
        let (rect, radius) = (self.spot(rect), self.on(radius));
        let [left, top, width, height] = rect;
        if pixels.len() < (wide * high * 4) as usize {
            return;
        }
        // where between two of the picture's pixels one of the box's falls, in 256ths
        let place = |i: i32, size: i32, from: i32| {
            let at = ((i * 2 + 1) * from * 128 / size - 128).clamp(0, (from - 1) * 256);
            (at >> 8, ((at >> 8) + 1).min(from - 1), (at & 255) as u32)
        };
        let columns: Vec<_> = (0..width).map(|x| place(x, width, wide)).collect();
        for y in 0..height {
            let (y0, y1, fy) = place(y, height, high);
            for (x, &(x0, x1, fx)) in columns.iter().enumerate() {
                let of = |x: i32, y: i32, i: usize| pixels[((y * wide + x) * 4) as usize + i] as u32;
                let mix = |i: usize| {
                    let (a, b) = (of(x0, y0, i) * (256 - fx) + of(x1, y0, i) * fx, of(x0, y1, i) * (256 - fx) + of(x1, y1, i) * fx);
                    (a * (256 - fy) + b * fy + 32768) >> 16
                };
                let colour = mix(0) << 16 | mix(1) << 8 | mix(2);
                self.blend(left + x as i32, top + y, colour, Self::corner(rect, radius, left + x as i32, top + y));
            }
        }
    }
}
