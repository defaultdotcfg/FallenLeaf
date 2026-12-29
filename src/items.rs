//! every item there is to have, read from the player's own copy of the title: their names and which kind each is of. Nothing
//! of it comes along w/ the port
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::rc::Rc;

/// the first item's number
const FIRST: u16 = 0x2000;
/// an item's part of the table, and where in it its kind is
const EACH: usize = 30;
const KIND: usize = 10;

/// the menu's groups and the title's own kinds in each. What only exists on the ground, on a house or in a favour that's
/// being done isn't here, nor what's lent and the forged art
pub const GROUPS: [(&str, &[u8]); 20] = [
    ("Móveis", &[0x05]),
    ("Giroides", &[0x2E]),
    ("Paredes e pisos", &[0x03, 0x04]),
    ("Obras de arte", &[0x54, 0x58]),
    ("Camisetas e vestidos", &[0x06, 0x07, 0x08]),
    ("Calças e meias", &[0x09, 0x0A]),
    ("Sapatos", &[0x0B]),
    ("Chapéus e acessórios", &[0x0C, 0x0D, 0x25]),
    ("Ferramentas", &[0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16]),
    ("Guarda-chuvas e brinquedos", &[0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x22, 0x23]),
    ("Frutas, cogumelos e doces", &[0x33, 0x34, 0x3E, 0x52, 0x53, 0x87, 0x1E, 0x1F, 0x20, 0x21, 0x73, 0x74, 0x71]),
    ("Conchas e minérios", &[0x3C, 0x42, 0x43]),
    ("Peixes", &[0x27]),
    ("Criaturas do mar", &[0x28]),
    ("Insetos", &[0x24]),
    ("Fósseis", &[0x2B, 0x2C, 0x2D]),
    ("Músicas", &[0x2F]),
    ("Flores e mudas", &[0x36, 0x37, 0x38, 0x40, 0x46]),
    ("Retratos dos vizinhos", &[0x84]),
    ("Cartas, Bells e outros", &[0x02, 0x29, 0x2A, 0x39, 0x41, 0x44, 0x45, 0x49, 0x4A, 0x72, 0x95, 0x99]),
];
/// no group in particular
pub const ALL: usize = GROUPS.len();

pub struct Items {
    kinds: Vec<u8>,
    /// in English and in Spanish
    names: [Vec<String>; 2],
    /// each item's picture, and where each of those is in the title's file of them
    pictures: Vec<u16>,
    file: Vec<u8>,
    places: HashMap<u16, usize>,
    /// those seen so far, made when they're first shown
    kept: RefCell<HashMap<u16, Rc<Vec<u8>>>>,
}

/// the title's pictures are this wide and high, colour in ETC1 w/ the alpha b4 each block, and shown from twice that
const SMALL: usize = 32;
pub const PICTURE: usize = SMALL * 2;

/// the number of the picture's file by the one an item tells, as the title has them
const FILES: [u16; 507] = [
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 39,
    39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 39, 69, 69, 69, 69, 69, 69, 69, 69,
    69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 69, 109, 109, 109, 109,
    109, 109, 109, 109, 109, 109, 119, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149,
    150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, 178, 179,
    180, 181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209,
    210, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 222, 223, 224, 225, 226, 227, 228, 230, 231, 232, 233, 234, 235, 236, 237, 238, 239, 240,
    241, 242, 243, 245, 246, 247, 248, 249, 250, 251, 252, 253, 254, 255, 256, 257, 258, 259, 260, 261, 262, 263, 264, 265, 266, 267, 268, 269, 270, 271,
    272, 273, 274, 275, 276, 277, 278, 279, 280, 281, 282, 283, 284, 285, 286, 287, 288, 289, 290, 291, 292, 293, 294, 295, 296, 297, 298, 299, 300, 301,
    302, 303, 304, 305, 306, 307, 308, 309, 310, 311, 312, 313, 314, 315, 316, 317, 318, 319, 320, 321, 322, 323, 324, 325, 326, 327, 328, 329, 330, 331,
    332, 333, 334, 335, 337, 338, 339, 342, 343, 345, 346, 347, 348, 349, 360, 361, 362, 351, 352, 353, 354, 355, 356, 357, 358, 359, 363, 364, 365, 368,
    370, 371, 372, 373, 374, 375, 376, 377, 378, 379, 380, 381, 382, 383, 384, 385, 386, 387, 388, 389, 390, 391, 392, 394, 395, 396, 397, 398, 399, 400,
    401, 402, 403, 404, 405, 406, 407, 408, 409, 410, 411, 412, 413, 414, 415, 416, 417, 418, 419, 420, 421, 422, 423, 424, 425, 426, 427, 428, 429, 430,
    431, 432, 433, 434, 435, 436, 437, 438, 439, 440, 441, 442, 443, 444, 446, 447, 448, 449, 450, 451, 452, 453, 454, 455, 456, 457, 458, 459, 460, 462,
    463, 464, 465, 466, 467, 469, 470, 471, 472, 473, 474, 475, 476, 477, 478, 479, 480, 481, 482, 483, 484, 485, 486, 487, 488, 489, 490, 491, 492, 493,
    494, 495, 496, 497, 498, 499, 500, 501, 502, 503, 504, 505, 506, 507, 1, 509, 510, 511, 512, 513, 514, 515, 516, 517, 518, 519, 520, 521, 393, 508,
    468, 369, 366, 522,
];

/// where each `icn_123.bclim` begins in the file of them
fn places(file: &[u8]) -> Option<HashMap<u16, usize>> {
    if file.get(..4)? != b"darc" {
        return None;
    }
    let table = word(file, 0x10)? as usize;
    let count = word(file, table.checked_add(8)?)? as usize;
    let names = table.checked_add(count.checked_mul(12)?)?;
    file.get(table..names)?;
    Some((1..count).filter_map(|n| {
        let at = table + n * 12;
        let (name, from, size) = (word(file, at)?, word(file, at + 4)? as usize, word(file, at + 8)? as usize);
        let name: String = file.get(names + (name & 0xFF_FFFF) as usize..)?.chunks_exact(2).map(|c| char::from(c[0])).take_while(|&c| c != '\0').take(16).collect();
        let number = name.strip_prefix("icn_")?.strip_suffix(".bclim")?.parse().ok()?;
        // its size and kind are told at its end
        let end = from.checked_add(size)?;
        let tail = file.get(end.checked_sub(12)?..end)?;
        (size >= SMALL * SMALL + 12 && tail[..8] == [SMALL as u8, 0, SMALL as u8, 0, 11, 0, 0, 0]).then_some((number, from))
    }).collect())
}

/// RGBA
fn decoded(bytes: &[u8]) -> Vec<u8> {
    const LIGHTS: [[i32; 2]; 8] = [[2, 8], [5, 17], [9, 29], [13, 42], [18, 60], [24, 80], [33, 106], [47, 183]];
    let mut out = vec![0; SMALL * SMALL * 4];
    for (n, block) in bytes.chunks_exact(16).take(SMALL * SMALL / 16).enumerate() {
        let half = |at: usize| u64::from_le_bytes(block[at..at + 8].try_into().unwrap());
        let (alpha, code) = (half(0), half(8));
        let bits = |at: u32, many: u32| (code >> at & ((1 << many) - 1)) as i32;
        let (flip, near) = (bits(32, 1) == 1, bits(33, 1) == 1);
        let colours: [[i32; 3]; 2] = if near {
            let wide = |v: i32| v << 3 | v >> 2;
            let one = [59, 51, 43].map(|at| bits(at, 5));
            let off = [56, 48, 40].map(|at| bits(at, 3)).map(|v| if v > 3 { v - 8 } else { v });
            [one.map(wide), std::array::from_fn(|i| wide(one[i] + off[i] & 31))]
        } else {
            [[60, 52, 44].map(|at| bits(at, 4) * 17), [56, 48, 40].map(|at| bits(at, 4) * 17)]
        };
        let lights = [LIGHTS[bits(37, 3) as usize], LIGHTS[bits(34, 3) as usize]];
        // four blocks to a tile of eight, across and then down, as the tiles are
        let (tile, part) = (n / 4, n % 4);
        let (left, top) = (tile % (SMALL / 8) * 8 + part % 2 * 4, tile / (SMALL / 8) * 8 + part / 2 * 4);
        for k in 0..16 {
            let (x, y) = (k / 4, k % 4);
            let side = (if flip { y } else { x } >= 2) as usize;
            let light = lights[side][bits(k as u32, 1) as usize] * if bits(k as u32 + 16, 1) == 1 { -1 } else { 1 };
            let to = ((top + y) * SMALL + left + x) * 4;
            (0..3).for_each(|i| out[to + i] = (colours[side][i] + light).clamp(0, 255) as u8);
            out[to + 3] = (alpha >> (k * 4) & 15) as u8 * 17;
        }
    }
    out
}

/// twice as large, slanted edges as such and not as stairs: a corner takes the colour of the two beside it that are alike
fn doubled(small: &[u8]) -> Vec<u8> {
    let of = |x: i32, y: i32| {
        let at = ((y.clamp(0, SMALL as i32 - 1) as usize) * SMALL + x.clamp(0, SMALL as i32 - 1) as usize) * 4;
        <[u8; 4]>::try_from(&small[at..at + 4]).unwrap()
    };
    // what can't be seen is all the same
    let like = |a: [u8; 4], b: [u8; 4]| a[3] < 32 && b[3] < 32 || (0..4).map(|i| a[i].abs_diff(b[i]) as u32).sum::<u32>() < 60;
    let mut out = vec![0; PICTURE * PICTURE * 4];
    for y in 0..PICTURE as i32 {
        for x in 0..PICTURE as i32 {
            let (cx, cy) = (x / 2, y / 2);
            let (dx, dy) = (x % 2 * 2 - 1, y % 2 * 2 - 1);
            let (beside, above, across, below) = (of(cx + dx, cy), of(cx, cy + dy), of(cx - dx, cy), of(cx, cy - dy));
            let slant = like(beside, above) && !like(beside, below) && !like(above, across);
            let pixel = if slant { beside } else { of(cx, cy) };
            out[((y as usize) * PICTURE + x as usize) * 4..][..4].copy_from_slice(&pixel);
        }
    }
    out
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// a file inside the update, by its folders and name
struct Update<F> {
    file: F,
    data: u64,
    dirs: Vec<u8>,
    files: Vec<u8>,
}

impl<F: Read + Seek> Update<F> {
    fn read(file: &mut F, at: u64, size: usize) -> Option<Vec<u8>> {
        // (nothing asked for here is anywhere near that)
        if size > 32 << 20 {
            return None;
        }
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut out = vec![0; size];
        file.read_exact(&mut out).ok()?;
        Some(out)
    }

    fn new(mut file: F) -> Option<Self> {
        let head = Self::read(&mut file, 0, 0x20)?;
        let round = |n: u32| (n as u64 + 63) & !63;
        let content = round(word(&head, 0)?) + round(word(&head, 8)?) + round(word(&head, 12)?) + round(word(&head, 16)?);
        let head = Self::read(&mut file, content, 0x200)?;
        if &head[0x100..0x104] != b"NCCH" {
            return None;
        }
        let base = content + word(&head, 0x1B0)? as u64 * 0x200 + 0x1000;
        let head = Self::read(&mut file, base, 0x28)?;
        let dirs = Self::read(&mut file, base + word(&head, 12)? as u64, word(&head, 16)? as usize)?;
        let files = Self::read(&mut file, base + word(&head, 28)? as u64, word(&head, 32)? as usize)?;
        Some(Update { file, data: base + word(&head, 36)? as u64, dirs, files })
    }

    /// the entry of that name in a list where each tells the next one; its name's length is `head` - 4 in
    fn find(table: &[u8], mut at: u32, head: usize, name: &str) -> Option<usize> {
        let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for _ in 0..table.len() / head {
            let here = at as usize;
            let size = word(table, here + head - 4)? as usize;
            if table.get(here + head..here + head + size)? == name {
                return Some(here);
            }
            at = word(table, here + 4)?;
        }
        None
    }

    fn get(&mut self, path: &str) -> Option<Vec<u8>> {
        let mut dir = 0;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_some() {
                dir = Self::find(&self.dirs, word(&self.dirs, dir + 8)?, 24, part)?;
            } else {
                let at = Self::find(&self.files, word(&self.dirs, dir + 12)?, 32, part)?;
                let from = u64::from_le_bytes(self.files.get(at + 8..at + 16)?.try_into().ok()?);
                return Self::read(&mut self.file, self.data + from, word(&self.files, at + 16)? as usize);
            }
        }
        None
    }
}

/// a line of the title's, w/o its marks
fn plain(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let (mut out, mut at) = (Vec::new(), 0);
    while at < units.len() && units[at] != 0 {
        match units[at] {
            // which group, which of it, how many bytes, and those
            0x0E => at += 3 + units.get(at + 3).map_or(0, |&size| size as usize / 2),
            0x0F => at += 2,
            unit if unit >= 0x20 => out.push(unit),
            _ => {}
        }
        at += 1;
    }
    String::from_utf16_lossy(&out).trim().to_owned()
}

/// each language's lines, one after the other in the file
fn lines(bytes: &[u8]) -> Vec<Vec<String>> {
    let mut heads: Vec<usize> = bytes.windows(8).enumerate().filter(|(_, eight)| eight == b"MsgStdBn").map(|(at, _)| at).collect();
    heads.push(bytes.len());
    let one = |book: &[u8]| {
        let mut at = 0x20;
        while let (Some(kind), Some(size)) = (book.get(at..at + 4), word(book, at + 4)) {
            let part = book.get(at + 16..at + 16 + size as usize)?;
            if kind == b"TXT2" {
                let count = word(part, 0)? as usize;
                return (0..count).map(|n| {
                    let from = word(part, 4 + n * 4)? as usize;
                    let to = if n + 1 < count { word(part, 8 + n * 4)? as usize } else { part.len() };
                    Some(plain(part.get(from..to)?))
                }).collect();
            }
            at += 16 + (size as usize + 15 & !15);
        }
        None
    };
    heads.windows(2).filter_map(|two| one(&bytes[two[0]..two[1]])).collect()
}

impl Items {
    pub fn read(update: &Path) -> Result<Items, String> {
        let file = std::fs::File::open(update).map_err(|_| "falta o arquivo update.cia")?;
        Self::from(file).ok_or_else(|| "não achei a lista de itens no update.cia".to_owned())
    }

    fn from(file: impl Read + Seek) -> Option<Items> {
        let mut update = Update::new(file)?;
        let table = update.get("Item/Param/Item.bin")?;
        let mut names = lines(&update.get("Script/Str/STR_Item_name.umsbt")?).into_iter();
        let english = names.next()?;
        let spanish = names.next().filter(|names| names.len() == english.len()).unwrap_or_else(|| english.clone());
        let kinds: Vec<u8> = table.chunks_exact(EACH).map(|one| one[KIND]).take(english.len()).collect();
        let pictures = table.chunks_exact(EACH).map(|one| u16::from_le_bytes([one[0], one[1]])).collect();
        // w/o them there's still the names
        let file = update.get("Layout/ItemWin/item_icon_tex.arc").unwrap_or_default();
        let places = places(&file).unwrap_or_default();
        (kinds.len() == english.len() && kinds.len() > 0x1000).then_some(Items { kinds, names: [english, spanish], pictures, file, places, kept: Default::default() })
    }

    /// the title's own picture of it, RGBA, PICTURE wide and high
    pub fn picture(&self, item: u32) -> Option<Rc<Vec<u8>>> {
        let told = *self.pictures.get((item as u16).checked_sub(FIRST)? as usize)?;
        let number = *FILES.get(told as usize)?;
        if let Some(made) = self.kept.borrow().get(&number) {
            return Some(made.clone());
        }
        let from = *self.places.get(&number)?;
        let made = Rc::new(doubled(&decoded(self.file.get(from..from + SMALL * SMALL)?)));
        self.kept.borrow_mut().insert(number, made.clone());
        Some(made)
    }

    /// as the title calls it, in Spanish when the menu is
    pub fn name(&self, item: u32) -> Option<&str> {
        let at = (item as u16).checked_sub(FIRST)? as usize;
        self.names[(crate::words::now() == 2) as usize].get(at).map(String::as_str).filter(|name| !name.is_empty())
    }

    /// which of the groups it's in
    pub fn group(&self, item: u32) -> Option<usize> {
        let at = (item as u16).checked_sub(FIRST)? as usize;
        // the island's are only lent
        if matches!(item as u16, 0x334C..=0x3364 if item % 4 == 0) || item as u16 == 0x26ED {
            return None;
        }
        let kind = *self.kinds.get(at)?;
        self.name(item)?;
        GROUPS.iter().position(|(_, kinds)| kinds.contains(&kind))
    }

    /// a group's items, or those of any that have that in the name, by their names
    /// that group's, or everything's, and of those what has that in its name
    pub fn list(&self, group: usize, search: &str) -> Vec<u16> {
        let search = search.trim().to_lowercase();
        let mut all: Vec<(String, u16)> = (FIRST..FIRST + self.kinds.len() as u16)
            .filter_map(|item| Some((item, self.group(item.into())?)))
            .filter_map(|(item, at)| Some((self.name(item.into())?.to_lowercase(), item, at)))
            .filter(|(name, _, at)| (group == ALL || *at == group) && name.contains(&search))
            .map(|(name, item, _)| (name, item))
            .collect();
        // bags of bells and turnips by how many, their numbers are in order
        all.sort_by(|a, b| {
            let many = |name: &str| name.starts_with(|c: char| c.is_ascii_digit());
            // what begins w/ it b4 what only has it somewhere
            let late = |name: &str| !name.starts_with(&search);
            if many(&a.0) && many(&b.0) { a.1.cmp(&b.1) } else { (late(&a.0), a).cmp(&(late(&b.0), b)) }
        });
        all.into_iter().map(|(_, item)| item).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_left_out_of_a_line() {
        let units = [0x0E, 0x0E, 0x400, 4, 0x200, 0xCDCD, 'a' as u16, 'p' as u16, 0, 'x' as u16];
        assert_eq!(plain(&units.iter().flat_map(|unit| unit.to_le_bytes()).collect::<Vec<u8>>()), "ap");
        assert!(Items::from(std::io::Cursor::new(vec![0u8; 4096])).is_none() && Items::from(std::io::Cursor::new(vec![0xFFu8; 4096])).is_none());
    }

    #[test]
    fn the_titles_own_items() {
        let Ok(path) = std::env::var("UPDATE") else { return };
        let start = std::time::Instant::now();
        let items = Items::read(Path::new(&path)).unwrap();
        println!("{} itens em {:?}", items.kinds.len(), start.elapsed());
        assert_eq!([0x2001, 0x208C, 0x3359, 0x22E1].map(|item| items.name(item).unwrap()), ["apple", "pearl-oyster shell", "shovel", "bitterling"]);
        assert_eq!((items.group(0x3358), items.group(0x33BF), items.name(0x7FFE)), (None, None, None));
        for (n, (name, _)) in GROUPS.iter().enumerate() {
            let list = items.list(n, "");
            println!("{name}: {} {:?}", list.len(), list.iter().take(5).map(|&i| items.name(i.into()).unwrap()).collect::<Vec<_>>());
            assert!(!list.is_empty());
        }
        assert_eq!(items.list(ALL, " SAND DOLL"), [0x2094]);
        assert!(items.list(0, "sand doll").is_empty() && items.list(items.group(0x2094).unwrap(), "sand doll") == [0x2094]);
        assert_eq!(items.list(ALL, "").len(), (0..GROUPS.len()).map(|n| items.list(n, "").len()).sum::<usize>());
        // nearly all there is to pick has a picture
        let start = std::time::Instant::now();
        let all: Vec<u16> = (0..GROUPS.len()).flat_map(|n| items.list(n, "")).collect();
        let bare: Vec<_> = all.iter().filter(|&&item| items.picture(item.into()).is_none()).map(|&item| items.name(item.into()).unwrap()).collect();
        println!("{} imagens para {} itens em {:?}, sem: {} {:?}", items.kept.borrow().len(), all.len(), start.elapsed(), bare.len(), &bare[..bare.len().min(12)]);
        assert!(items.places.len() > 300 && bare.len() * 50 < all.len());
        assert!(all.iter().filter_map(|&item| items.picture(item.into())).all(|one| one.len() == PICTURE * PICTURE * 4));
        // the stack rules only speak of what's in the table
        crate::words::speak(2);
        assert_eq!(items.name(0x2001), Some("manzana"));
    }
}
