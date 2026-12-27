//! what a resident looks like, put together from the title's own pictures: each hair w/ the first face, black, how much
//! white hair adds and the darkest tan takes, and each face w/ every colour of eyes
use crate::save::{Clothes, Looks};
use std::collections::HashMap;

/// how much of somebody is shown
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Bust,
    Whole,
    Top,
    Feet,
}

/// the clothes' own pictures: a whole figure, and where each kind of piece is on it, each piece w/ how much the darkest
/// tan takes
struct Wear {
    file: &'static [u8],
    side: usize,
    /// where the looks' picture is in it
    bust: [usize; 3],
    kinds: [[usize; 5]; 3],
    parts: Vec<(usize, usize)>,
}

fn number(file: &[u8], at: usize) -> Result<usize, &'static str> {
    file.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("figuras cortadas")
}

fn list(file: &[u8], start: usize) -> Result<Vec<(usize, usize)>, &'static str> {
    let count = number(file, start)?;
    let mut at = start + 4 + count * 4;
    (0..count).map(|n| {
        let size = number(file, start + 4 + n * 4)?;
        file.get(at..at + size).ok_or("figuras cortadas")?;
        at += size;
        Ok((at - size, size))
    }).collect()
}

impl Wear {
    fn new(file: &'static [u8]) -> Result<Wear, String> {
        if file.get(..4) != Some(b"WEAR") {
            return Err("roupas desconhecidas".into());
        }
        let mut at = 0;
        let mut next = || { at += 4; number(file, at) };
        let (side, bust) = (next()?, [next()?, next()?, next()?]);
        let mut kinds = [[0; 5]; 3];
        for value in kinds.iter_mut().flatten() {
            *value = next()?;
        }
        Ok(Wear { file, side, bust, kinds, parts: list(file, 80)? })
    }

    fn picture(&self, n: usize) -> Option<Vec<u8>> {
        let (at, size) = *self.parts.get(n)?;
        decoded(&self.file[at..at + size]).ok()
    }
}

pub struct Portraits {
    wear: Wear,
    /// a figure's pieces decoded so far
    worn: HashMap<usize, Vec<u8>>,
    file: &'static [u8],
    /// the pictures' side
    pub side: usize,
    /// where the faces differ: left, top, width, height
    face: [usize; 4],
    /// per colour of hair and per tan, how much of what's added or taken, in 256ths of each channel
    shares: [[i32; 3]; 32],
    /// where in the file each part is
    parts: Vec<(usize, usize)>,
    mask: Vec<u8>,
    /// the parts decoded so far, RGB
    kept: HashMap<usize, Vec<u8>>,
    /// whole ones, the same few are asked for again and again
    made: HashMap<(Looks, bool, Clothes, Part), std::rc::Rc<Vec<u8>>>,
}

fn decoded(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(|error| error.to_string())?;
    let mut out = vec![0; reader.output_buffer_size().ok_or("imagem grande demais")?];
    reader.next_frame(&mut out).map_err(|error| error.to_string())?;
    Ok(out)
}

impl Portraits {
    pub fn new(file: &'static [u8], wear: &'static [u8]) -> Result<Portraits, String> {
        let number = |at: usize| file.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("figuras cortadas");
        if file.get(..4) != Some(b"LOOK") {
            return Err("figuras desconhecidas".into());
        }
        let shares = std::array::from_fn(|row| std::array::from_fn(|i| { let at = 24 + (row * 3 + i) * 2; file.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]) as i32) }));
        let count = number(216)?;
        let mut at = 220 + count * 4;
        let mut parts = Vec::new();
        for n in 0..count {
            let size = number(220 + n * 4)?;
            file.get(at..at + size).ok_or("figuras cortadas")?;
            parts.push((at, size));
            at += size;
        }
        let (start, size) = *parts.first().ok_or("sem figuras")?;
        Ok(Portraits { wear: Wear::new(wear)?, worn: HashMap::new(), file, side: number(4)?, face: [number(8)?, number(12)?, number(16)?, number(20)?], shares, mask: decoded(&file[start..start + size])?, parts, kept: HashMap::new(), made: HashMap::new() })
    }

    fn part(&mut self, n: usize) -> Option<()> {
        if !self.kept.contains_key(&n) {
            let (at, size) = *self.parts.get(n)?;
            // a few of them at a time, each hair is over 400 KB
            if self.kept.len() > 16 {
                self.kept.clear();
            }
            self.kept.insert(n, decoded(&self.file[at..at + size]).ok()?);
        }
        Some(())
    }

    /// RGBA, and its side
    pub fn picture(&mut self, looks: Looks, woman: bool, clothes: Clothes, part: Part) -> Option<(std::rc::Rc<Vec<u8>>, usize)> {
        let [left, top, side] = match part {
            Part::Bust => self.wear.bust,
            Part::Whole => [0, 0, self.wear.side],
            Part::Top => [86, 134, 132],
            Part::Feet => [118, 232, 68],
        };
        // (feet and tops look the same whatever the face)
        let key = (looks, woman, clothes, part);
        if let Some(made) = self.made.get(&key) {
            return Some((made.clone(), side));
        }
        let whole = self.figure(looks, woman, clothes)?;
        let row = self.wear.side * 4;
        let made = std::rc::Rc::new((top..top + side).flat_map(|y| whole[y * row + left * 4..][..side * 4].iter().copied()).collect::<Vec<u8>>());
        if self.made.len() >= 40 {
            self.made.clear();
        }
        self.made.insert(key, made.clone());
        Some((made, side))
    }

    fn piece(&mut self, n: usize) -> Option<()> {
        if !self.worn.contains_key(&n) {
            if self.worn.len() > 40 {
                self.worn.clear();
            }
            self.worn.insert(n, self.wear.picture(n)?);
        }
        Some(())
    }

    /// all of somebody, dressed
    fn figure(&mut self, looks: Looks, woman: bool, clothes: Clothes) -> Option<Vec<u8>> {
        let bust = self.make(looks, woman)?;
        let tone = self.shares[16 + usize::from(looks[4]).min(15)];
        let side = self.wear.side;
        // the ground they're on, then the looks, then each piece
        let mut wanted = vec![(0, None, [0, 0, side, side])];
        let mut first = 1;
        for (n, [left, top, width, height, count]) in self.wear.kinds.into_iter().enumerate() {
            if usize::from(clothes[n]) < count {
                wanted.push((first + 1 + usize::from(clothes[n]), Some(first), [left, top, width, height]));
            }
            first += 1 + count;
        }
        for (picture, mask, _) in &wanted {
            self.piece(*picture)?;
            if let Some(mask) = mask { self.piece(*mask)?; }
        }
        // (decoding may have let go of the first ones)
        for (picture, mask, _) in &wanted {
            self.piece(*picture)?;
            if let Some(mask) = mask { self.piece(*mask)?; }
        }
        let hair = 1 + usize::from(looks[0]).min(33);
        self.part(hair)?;
        let hairs = &self.kept[&hair];
        let [across, down, small] = self.wear.bust;
        let mut out = vec![255; side * side * 4];
        for (picture, mask, [left, top, width, height]) in wanted {
            let (pixels, mask) = (&self.worn[&picture], mask.map(|mask| &self.worn[&mask]));
            for y in 0..height {
                for x in 0..width {
                    let spot = y * width + x;
                    if mask.is_some_and(|mask| mask[spot] == 0) {
                        continue;
                    }
                    let (px, py) = (left + x, top + y);
                    // long hair falls over the shoulders
                    let bust = px >= across && px < across + small && py >= down && py < down + small;
                    if mask.is_some() && bust {
                        let at = ((py - down) * small + px - across) * 3 + small * small * 3;
                        if hairs[at..at + 3].iter().any(|&add| add > 6) {
                            continue;
                        }
                    }
                    for i in 0..3 {
                        let less = pixels[(width * height + spot) * 3 + i] as i32;
                        out[(py * side + px) * 4 + i] = (pixels[spot * 3 + i] as i32 + (128 - less * tone[i] >> 8)).clamp(0, 255) as u8;
                    }
                }
            }
            if mask.is_none() {
                for y in 0..small {
                    out[((down + y) * side + across) * 4..][..small * 4].copy_from_slice(&bust[y * small * 4..][..small * 4]);
                }
            }
        }
        Some(out)
    }

    fn make(&mut self, looks: Looks, woman: bool) -> Option<Vec<u8>> {
        let [hair, colour, face, eyes, tan] = looks.map(usize::from);
        let (hair, face) = (1 + hair.min(33), 35 + face.min(11) + if woman { 12 } else { 0 });
        if self.kept.len() > 14 {
            self.kept.clear();
        }
        self.part(hair)?;
        self.part(face)?;
        let (hairs, faces) = (&self.kept[&hair], &self.kept[&face]);
        let (hue, tone) = (self.shares[colour.min(15)], self.shares[16 + tan.min(15)]);
        let [left, top, width, height] = self.face;
        let whole = self.side * self.side * 3;
        let mut out = Vec::with_capacity(self.side * self.side * 4);
        for y in 0..self.side {
            for x in 0..self.side {
                let at = (y * self.side + x) * 3;
                let adds = &hairs[whole + at..whole + at + 3];
                let inside = x >= left && x < left + width && y >= top && y < top + height;
                let spot = if inside { (y - top) * width + x - left } else { 0 };
                let own = inside && self.mask[spot] != 0 && adds.iter().all(|&add| add <= 6);
                for i in 0..3 {
                    let (base, more, less) = if own {
                        let of = |n: usize| faces[(n * width * height + spot) * 3 + i] as i32;
                        (of(eyes.min(5)), 0, of(6))
                    } else {
                        (hairs[at + i] as i32, adds[i] as i32, hairs[whole * 2 + at + i] as i32)
                    };
                    out.push((base + (more * hue[i] - less * tone[i] + 128 >> 8)).clamp(0, 255) as u8);
                }
                out.push(255);
            }
        }
        Some(out)
    }
}
