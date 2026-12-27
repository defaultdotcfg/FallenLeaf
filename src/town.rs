//! a town made ahead of the game: its map drawn by the title's own function, where the tent may go, who lives there, and a
//! save in which the mayor already has the card
use crate::save::{seal, SIZE};

/// a map drawn again is given back as it was
pub type Draw = Box<dyn FnMut(u32, u32) -> Result<Vec<u8>, String>>;

/// where the title keeps the save it writes, the town in it, and the numbers the four maps come from
pub const LIVE: u32 = 0x31F2_7080;
pub const BLOCK: u32 = LIVE + 0x53480;
pub const SEEDS: u32 = 0x00AD_6B90;
pub const DRAW: u32 = 0x0027_C884;

pub const VILLAGERS: usize = 5;
const VILLAGER: usize = 0x2518;
const VILLAGERS_AT: usize = 0x292D0;
const PERSONALITY: usize = 2;
/// the buildings, 58 of a number and where, and how many there are
const BUILDINGS: usize = 0x4BE88;
const COUNT: usize = 0x4BE84;
const NONE: u16 = 0xFC;
/// seven by six squares of the map, then what lies on the inner five by four, 16 cells a side
const ACRES: usize = 0x53484;
const ITEMS: usize = 0x534D8;
const NOTHING: u32 = 0x7FFE;
const FRUIT: usize = 0x6223A;
const GROUNDS: usize = 174;
const GRASS: u8 = 0x14;
/// a square's picture, a side
const TILE: usize = 64;
/// the inner squares' cells, the outer ones are 16 more each way
pub const WIDE: usize = 80;
pub const HIGH: usize = 64;
/// what of the save is the map's
const PARTS: [(usize, usize); 3] = [(0x4BE88, 0x50324), (0x53480, 0x5BF50), (0x6FEB6, 0x70DAD)];
/// the mayor's place in the template
const MAYOR: usize = 0xA0;

pub struct Villager {
    pub id: u16,
    /// the title's own number for it
    pub personality: u8,
    pub name: &'static str,
    pub species: &'static str,
    /// what's not the same in all of them
    own: &'static [u8],
}

impl Villager {
    pub fn manner(&self) -> &'static str {
        ["Preguiçoso", "Atlético", "Rabugento", "Convencido", "Meiga", "Animada", "Esnobe", "Irmãzona"][self.personality as usize & 7]
    }
}

pub struct Kit {
    pages: &'static [u8],
    template: &'static [u8],
    pub villagers: Vec<Villager>,
    differ: Vec<usize>,
    base: &'static [u8],
    ground: &'static [u8],
    tiles: &'static [u8],
    friends: &'static [u8],
    format: &'static [u8],
    /// the marks of the title's own map, 16x16 RGBA each
    pub icons: &'static [u8],
    /// the photos and the names of all there are, the ones no town begins w/ too, by their number
    photos: &'static [u8],
    names: Vec<&'static str>,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// a number out of nothing much, good enough for a draw
pub fn stir(luck: &mut u64) -> u32 {
    *luck = luck.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mixed = (*luck ^ *luck >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    (mixed >> 33) as u32
}

/// what the save is made of besides the map
pub struct Wishes {
    pub name: String,
    pub town: String,
    /// day and month
    pub birthday: (u8, u8),
    pub tent: (usize, usize),
    pub villagers: [usize; VILLAGERS],
    /// year, month and day it is now, and the seconds since midnight
    pub day: (u16, u8, u8),
    pub clock: u32,
    /// of the five
    pub fruit: u8,
    /// the mayor's and the town's
    pub numbers: (u16, u16),
}

/// days since 2000 began
fn days((year, month, day): (u16, u8, u8)) -> i64 {
    let (year, month) = if month <= 2 { (year as i64 - 1, month as i64 + 12) } else { (year as i64, month as i64) };
    365 * year + year / 4 - year / 100 + year / 400 + (153 * (month - 3) + 2) / 5 + day as i64 - 1 - 730_425
}

/// the day b4
pub fn before((year, month, day): (u16, u8, u8)) -> (u16, u8, u8) {
    match (month, day) {
        (1, 1) => (year - 1, 12, 31),
        (_, 1) => (year, month - 1, longest(month - 1, year % 4 == 0 && (year % 100 != 0 || year % 400 == 0))),
        _ => (year, month, day - 1),
    }
}

pub fn longest(month: u8, leap: bool) -> u8 {
    match month {
        2 => 28 + leap as u8,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// in every place the same bytes are
fn swap(save: &mut [u8], old: &[u8], new: &[u8]) -> usize {
    let (mut at, mut count) = (0, 0);
    while at + old.len() <= save.len() {
        if save[at] == old[0] && save[at..at + old.len()] == *old {
            save[at..at + old.len()].copy_from_slice(new);
            (at, count) = (at + old.len(), count + 1);
        } else {
            at += 1;
        }
    }
    count
}

fn name(number: u16, text: &str, size: usize) -> Vec<u8> {
    let mut out = number.to_le_bytes().to_vec();
    out.extend(text.encode_utf16().take(8).flat_map(u16::to_le_bytes));
    out.resize(size, 0);
    out
}

/// a name as the title takes it: eight letters at most, none it may lack
pub fn fit(text: &str) -> String {
    let fine = |c: &char| matches!(c, ' ' | '-' | '.' | '\'' | '!' | '&' | '0'..='9' | 'A'..='Z' | 'a'..='z') || ('\u{c0}'..='\u{ff}').contains(c) && !matches!(c, '×' | '÷');
    text.trim().chars().filter(fine).take(8).collect::<String>().trim().to_owned()
}

impl Kit {
    pub fn new(bytes: &'static [u8]) -> Result<Kit, String> {
        let wrong = || "dados do assistente estragados".to_owned();
        if bytes.get(..4) != Some(b"TOWN") || u32_at(bytes, 4) != 10 {
            return Err(wrong());
        }
        let mut at = 48;
        let mut parts = [&bytes[..0]; 10];
        for (n, part) in parts.iter_mut().enumerate() {
            let size = u32_at(bytes, 8 + 4 * n) as usize;
            *part = bytes.get(at..at + size).ok_or_else(wrong)?;
            at += size;
        }
        let [pages, template, people, ground, tiles, friends, format, icons, photos, names] = parts;
        let (count, varying) = (u16_at(people, 0) as usize, u16_at(people, 2) as usize);
        let differ = (0..varying).map(|n| u16_at(people, 4 + 2 * n) as usize).collect();
        let base = &people[4 + 2 * varying..][..VILLAGER];
        let mut at = 4 + 2 * varying + VILLAGER;
        let text = |bytes: &'static [u8]| std::str::from_utf8(bytes).map_err(|_| wrong());
        let mut villagers = Vec::with_capacity(count);
        for _ in 0..count {
            let (first, second) = (people[at + 3] as usize, people[at + 4] as usize);
            villagers.push(Villager {
                id: u16_at(people, at),
                personality: people[at + 2],
                name: text(&people[at + 5..][..first])?,
                species: text(&people[at + 5 + first..][..second])?,
                own: &people[at + 5 + first + second..][..varying],
            });
            at += 5 + first + second + varying;
        }
        Ok(Kit { pages, template, villagers, differ, base, ground, tiles, friends, format, icons, photos, names: text(names)?.split('\n').collect() })
    }

    /// the memory the title's function needs
    pub fn pages(&self) -> impl Iterator<Item = (u32, Box<[u8; 4096]>)> + '_ {
        self.pages.chunks_exact(4100).map(|page| (u32_at(page, 0), Box::new(page[4..].try_into().unwrap())))
    }

    /// 64x64 RGBA
    pub fn photo(&self, n: usize) -> &'static [u8] {
        self.face(self.villagers[n].id).map_or(&[], |(_, photo)| photo)
    }

    /// the name and the photo of the one w/ that number, none for an empty house
    pub fn face(&self, id: u16) -> Option<(&'static str, &'static [u8])> {
        const EACH: usize = 64 * 64 * 4;
        Some((*self.names.get(id as usize)?, self.photos.get(id as usize * EACH..(id as usize + 1) * EACH)?))
    }

    pub fn friends(&self) -> &'static [u8] {
        self.friends
    }

    pub fn format(&self) -> &'static [u8] {
        self.format
    }

    fn record(&self, n: usize) -> Vec<u8> {
        let mut out = self.base.to_vec();
        for (&at, &byte) in self.differ.iter().zip(self.villagers[n].own) {
            out[at] = byte;
        }
        out
    }

    /// the ones chosen, and for the rest what the title does: nobody w/ the manner of another
    pub fn company(&self, chosen: &[usize], luck: &mut u64) -> [usize; VILLAGERS] {
        let mut all: Vec<usize> = chosen.iter().copied().take(VILLAGERS).collect();
        while all.len() < VILLAGERS {
            let free: Vec<u8> = [0, 1, 2, 4, 5, 6].into_iter().filter(|&p| all.iter().all(|&n| self.villagers[n].personality != p)).collect();
            let manner = free[stir(luck) as usize % free.len()];
            let who: Vec<usize> = (0..self.villagers.len()).filter(|&n| self.villagers[n].personality == manner).collect();
            all.push(who[stir(luck) as usize % who.len()]);
        }
        all.try_into().unwrap()
    }

    /// a whole save; `map` is the one the title's function left
    pub fn save(&self, map: &Map, wishes: &Wishes, luck: Option<&mut u64>) -> Result<Vec<u8>, String> {
        let mut save = self.template.to_vec();
        for (from, to) in PARTS {
            save[from..to].copy_from_slice(&map.bytes[from..to]);
        }
        if !map.spot(wishes.tent.0, wishes.tent.1) {
            return Err("a barraca não cabe nesse lugar".into());
        }
        let free = (0..58).find(|n| u16_at(&save, BUILDINGS + 4 * n) == NONE).ok_or("não há lugar para a barraca")?;
        let (x, y) = wishes.tent;
        save[BUILDINGS + 4 * free..][..4].copy_from_slice(&[0, 0, x as u8 + 16, y as u8 + 16]);
        save[COUNT] = free as u8 + 1;
        for down in y - 2..=y + 2 {
            for right in x - 2..=x + 2 {
                save[place(right, down)..][..4].copy_from_slice(&NOTHING.to_le_bytes());
            }
        }
        // the map is drawn w/ one kind of fruit tree, which the town's own takes the place of
        for n in 0..WIDE * HIGH {
            if u16_at(&save, ITEMS + 4 * n) == 0x3E {
                save[ITEMS + 4 * n] = 0x39 + 5 * wishes.fruit;
            }
        }
        save[FRUIT] = wishes.fruit;
        if let Some(luck) = luck {
            map.settle(&mut save, wishes.tent, luck);
        }
        let first = self.record(wishes.villagers[0]);
        for (n, &who) in wishes.villagers.iter().enumerate() {
            save[VILLAGERS_AT + VILLAGER * n..][..VILLAGER].copy_from_slice(&self.record(who));
        }
        // whose everything is, the template's own first
        let (who, town) = (save[MAYOR + 0x55A6..][..0x2A].to_vec(), save[MAYOR + 0x55BC..][..0x14].to_vec());
        let ours = name(wishes.numbers.1, &wishes.town, 0x14);
        let mut mayor = name(wishes.numbers.0, &wishes.name, 0x16);
        mayor.extend(&ours);
        let done = [swap(&mut save, &who, &mayor), swap(&mut save, &town, &ours), swap(&mut save, &first[0x874..0x888], &ours)];
        if done.contains(&0) {
            return Err("o modelo do save não é o esperado".into());
        }
        // the title's day begins at six
        let today = if wishes.clock < 6 * 3600 { before(wishes.day) } else { wishes.day };
        let mut time = |at: usize, seconds: i64| save[at..at + 8].copy_from_slice(&(seconds * 1_000_000_000).to_le_bytes());
        let (midnight, now) = (days(wishes.day) * 86_400, days(wishes.day) * 86_400 + wishes.clock as i64);
        for at in [0x8B80, 0x6FBCC] {
            time(at, days(today) * 86_400 + 6 * 3600);
        }
        // the week's Monday, and when something of the town's changes next, at nine and at five
        time(0x6E274, (days(today) - (days(today) + 5) % 7) * 86_400 + 6 * 3600);
        time(0x88600, midnight + match wishes.clock / 3600 { 0..9 => 9, 9..17 => 17, _ => 33 } * 3600);
        for at in [0x8EA8, 0x13328, 0x1D7A8, 0x27C28, 0x6FEA8, 0x885F8] {
            time(at, now);
        }
        // (each villager has one too, when it moved in)
        let places = [(0x5676, wishes.day), (0x6E45E, wishes.day), (0x6E60A, wishes.day), (0x6AE6C, today), (0x6AE70, today)];
        for (at, (year, month, day)) in places.into_iter().chain((0..VILLAGERS).map(|n| (VILLAGERS_AT + VILLAGER * n + 0x24DE, wishes.day))) {
            save[at..at + 2].copy_from_slice(&year.to_le_bytes());
            save[at + 2..at + 4].copy_from_slice(&[month, day]);
        }
        save[0x5674..0x5676].copy_from_slice(&[wishes.birthday.1, wishes.birthday.0]);
        // nobody has played in it yet
        for at in [MAYOR + 0x6BB0, 0x621B0] {
            save[at..at + 4].fill(0);
        }
        seal(&mut save);
        Ok(save)
    }
}

/// where a cell's item is
fn place(x: usize, y: usize) -> usize {
    ITEMS + 4 * ((y / 16 * 5 + x / 16) * 256 + y % 16 * 16 + x % 16)
}

/// what stands on a map from the start
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    House,
    Shop,
    Hall,
    Station,
    Plaza,
    /// the player's own
    Own,
    Bridge,
    Dock,
    Crossing,
}

impl Mark {
    pub fn icon(self, icons: &[u8]) -> &[u8] {
        &icons[self as usize * 1024..][..1024]
    }

    /// how far to the right and down of its cell the title draws it, in the icon's own pixels
    pub fn off(self) -> (i32, i32) {
        match self {
            Mark::Bridge => (0, 0),
            Mark::Dock => (0, 7),
            Mark::Crossing => (4, 0),
            _ => (1, -2),
        }
    }
}

/// one of the title's maps
pub struct Map {
    bytes: Vec<u8>,
    grass: Vec<bool>,
    /// where the tent may go
    spots: Vec<bool>,
}

impl Map {
    pub fn new(bytes: Vec<u8>, kit: &Kit) -> Result<Map, String> {
        if bytes.len() != SIZE || (0..42).any(|n| u16_at(&bytes, ACRES + 2 * n) as usize >= GROUNDS) {
            return Err("o jogo desenhou um mapa que não conheço".into());
        }
        let cell = |x: usize, y: usize| {
            let (x, y) = (x + 16, y + 16);
            let at = u16_at(&bytes, ACRES + 2 * (y / 16 * 7 + x / 16)) as usize * 256 + y % 16 * 16 + x % 16;
            (kit.ground[at], kit.ground[GROUNDS * 256 + at])
        };
        let buildings: Vec<(i32, i32)> = (0..58).map(|n| &bytes[BUILDINGS + 4 * n..][..4]).filter(|b| u16_at(b, 0) != NONE).map(|b| (b[2] as i32 - 16, b[3] as i32 - 16)).collect();
        let mut spots = vec![false; WIDE * HIGH];
        for y in 3..HIGH - 4 {
            for x in 3..WIDE - 3 {
                let level = cell(x, y).1;
                spots[y * WIDE + x] = (y - 3..=y + 4).all(|down| (x - 3..=x + 3).all(|right| cell(right, down) == (GRASS, level)))
                    && buildings.iter().all(|&(bx, by)| (bx - x as i32).abs().max((by - y as i32).abs()) >= 6)
                    // rocks stay where they are
                    && (y - 2..=y + 2).all(|down| (x - 2..=x + 2).all(|right| !(0x98..=0x9C).contains(&u16_at(&bytes, place(right, down)))));
            }
        }
        if !spots.contains(&true) {
            return Err("não há onde pôr a barraca neste mapa".into());
        }
        let grass = (0..WIDE * HIGH).map(|n| cell(n % WIDE, n / WIDE).0 == GRASS).collect();
        Ok(Map { grass, bytes, spots })
    }

    /// what the title puts out on the mayor's first day, which this save is already past: things in 27 of the trees, four
    /// rocks that may be hit and four fossils
    fn settle(&self, save: &mut [u8], tent: (usize, usize), luck: &mut u64) {
        let mut pick = |from: Vec<usize>, count: usize| {
            let (mut from, mut out) = (from, Vec::new());
            while out.len() < count && !from.is_empty() {
                out.push(from.swap_remove(stir(luck) as usize % from.len()));
            }
            out
        };
        let at = |n: usize| place(n % WIDE, n / WIDE);
        let of = |save: &[u8], wanted: &dyn Fn(u16) -> bool| (0..WIDE * HIGH).filter(|&n| wanted(u16_at(save, at(n)))).collect::<Vec<usize>>();
        let trees = pick(of(save, &|item| item == 0x26 || item == 0x2B), 27);
        for (n, tree) in trees.into_iter().enumerate() {
            // two pieces of furniture, five nests, the rest bells in two ways
            let kind = match n { 0 | 1 => 1, 2..=6 => 2, _ => 3 + pick(vec![0, 1], 1)[0] as u8 };
            let first = if save[at(tree)] == 0x26 { 0x70 } else { 0x75 };
            save[at(tree)] = first + kind;
        }
        for (n, rock) in pick(of(save, &|item| (0x98..=0x9C).contains(&item)), 4).into_iter().enumerate() {
            save[at(rock) + 2..at(rock) + 4].copy_from_slice(&[n as u8, 8]);
        }
        let buildings: Vec<(usize, usize)> = (0..58).map(|n| &self.bytes[BUILDINGS + 4 * n..][..4]).filter(|b| u16_at(b, 0) != NONE).map(|b| ((b[2] as usize).wrapping_sub(16), (b[3] as usize).wrapping_sub(16))).chain([tent]).collect();
        let free = (0..WIDE * HIGH).filter(|&n| {
            let (x, y) = (n % WIDE, n / WIDE);
            (1..WIDE - 1).contains(&x) && (1..HIGH - 1).contains(&y) && self.grass[n]
                && (y - 1..=y + 1).all(|down| (x - 1..=x + 1).all(|right| u32_at(save, place(right, down)) == NOTHING))
                && buildings.iter().all(|&(bx, by)| (bx as i32 - x as i32).abs().max((by as i32 - y as i32).abs()) >= 6)
        });
        for fossil in pick(free.collect(), 4) {
            save[at(fossil)..at(fossil) + 4].copy_from_slice(&0x8000_202Au32.to_le_bytes());
        }
    }

    pub fn spot(&self, x: usize, y: usize) -> bool {
        x < WIDE && y < HIGH && self.spots[y * WIDE + x]
    }

    pub fn places(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..WIDE * HIGH).filter(|&n| self.spots[n]).map(|n| (n % WIDE, n / WIDE))
    }

    /// the place the tent may go that's closest
    pub fn closest(&self, x: i32, y: i32) -> (usize, usize) {
        let far = |n: &usize| ((n % WIDE) as i32 - x).pow(2) + ((n / WIDE) as i32 - y).pow(2);
        let at = (0..WIDE * HIGH).filter(|&n| self.spots[n]).min_by_key(far).unwrap_or(0);
        (at % WIDE, at / WIDE)
    }

    /// the next place that way, a bit to the side if there's none right ahead
    pub fn step(&self, (x, y): (usize, usize), (right, down): (i32, i32)) -> (usize, usize) {
        let score = |n: usize| {
            let (dx, dy) = ((n % WIDE) as i32 - x as i32, (n / WIDE) as i32 - y as i32);
            let (along, across) = if right != 0 { (dx * right, dy.abs()) } else { (dy * down, dx.abs()) };
            (along > 0 && across <= along * 2).then_some(along + across * 3)
        };
        (0..WIDE * HIGH).filter(|&n| self.spots[n]).filter_map(|n| Some((score(n)?, n))).min().map_or((x, y), |(_, n)| (n % WIDE, n / WIDE))
    }

    /// what, where, and how far turned to the left
    pub fn marks(&self) -> Vec<(Mark, i32, i32, i32)> {
        (0..58)
            .map(|n| &self.bytes[BUILDINGS + 4 * n..][..4])
            .filter_map(|b| {
                let (mark, turned) = match u16_at(b, 0) {
                    0x08..=0x0C => (Mark::House, 0),
                    0x50 => (Mark::Hall, 0),
                    0x54 => (Mark::Station, 0),
                    0x58 => (Mark::Shop, 0),
                    0x59 => (Mark::Plaza, 0),
                    0x5A => (Mark::Crossing, 0),
                    0x5C => (Mark::Dock, 0),
                    // across the river, whichever way that runs
                    0x90 => (Mark::Bridge, 90),
                    0x91 => (Mark::Bridge, 45),
                    0x92 => (Mark::Bridge, 135),
                    0x93 => (Mark::Bridge, 0),
                    _ => return None,
                };
                Some((mark, b[2] as i32 - 16, b[3] as i32 - 16, turned))
            })
            .collect()
    }

    /// the inner squares, RGBA, four pixels a cell
    pub fn picture(&self, kit: &Kit) -> (Vec<u8>, (i32, i32)) {
        let (wide, high) = (5 * TILE, 4 * TILE);
        let mut out = vec![255; wide * high * 4];
        for y in 0..high {
            for x in 0..wide {
                let acre = u16_at(&self.bytes, ACRES + 2 * ((y / TILE + 1) * 7 + x / TILE + 1)) as usize;
                let from = (acre * TILE * TILE + y % TILE * TILE + x % TILE) * 3;
                out[(y * wide + x) * 4..][..3].copy_from_slice(&kit.tiles[from..from + 3]);
            }
        }
        (out, (wide as i32, high as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> Kit {
        Kit::new(include_bytes!("town.bin")).unwrap()
    }

    #[test]
    fn days_are_counted() {
        assert_eq!(days((2000, 1, 1)), 0);
        assert_eq!(days((2000, 3, 1)), 60);
        assert_eq!(days((2026, 6, 15)), 9662);
        assert_eq!(before((2026, 3, 1)), (2026, 2, 28));
        assert_eq!(before((2028, 3, 1)), (2028, 2, 29));
        assert_eq!(before((2027, 1, 1)), (2026, 12, 31));
    }

    #[test]
    fn names_fit() {
        assert_eq!(fit("  Vinícius Neves "), "Vinícius");
        assert_eq!(fit("日本ç"), "ç");
        assert_eq!(fit("Ana\n"), "Ana");
    }

    #[test]
    fn the_company_is_like_the_titles() {
        let (kit, mut luck) = (kit(), 1);
        assert_eq!(kit.villagers.len(), 278);
        assert!(kit.names.len() == 399 && (0..399).all(|id| kit.face(id).unwrap().1.chunks(4).filter(|p| p[3] == 255).count() > 3000));
        assert!(kit.villagers.iter().all(|one| kit.face(one.id).unwrap().0 == one.name) && kit.face(0xFFFF).is_none() && kit.face(399).is_none());
        for _ in 0..500 {
            let five = kit.company(&[], &mut luck);
            let mut manners = five.map(|n| kit.villagers[n].personality);
            manners.sort_unstable();
            assert!(manners.windows(2).all(|pair| pair[0] < pair[1]) && !manners.contains(&3) && !manners.contains(&7));
        }
        // five of one manner is up to who chose them
        let same: Vec<usize> = (0..278).filter(|&n| kit.villagers[n].personality == 0).take(4).collect();
        let five = kit.company(&same, &mut luck);
        assert!(five[..4] == same[..] && kit.villagers[five[4]].personality != 0);
    }

    /// against the same made by the first tool, which the game has opened
    #[test]
    fn the_save_is_the_one_that_was_tried() {
        let Ok(dir) = std::env::var("TOWNS") else { return };
        let kit = kit();
        let mut counts = Vec::new();
        for n in 0..64 {
            let map = Map::new(std::fs::read(format!("{dir}/{n}")).unwrap(), &kit).unwrap();
            counts.push(map.spots.iter().filter(|&&spot| spot).count());
            let at = map.closest(40, 32);
            assert!(map.spot(at.0, at.1) && map.marks().iter().filter(|mark| mark.0 == Mark::House).count() == 5);
            // one of each of the rest
            assert!([Mark::Shop, Mark::Hall, Mark::Station, Mark::Plaza, Mark::Bridge, Mark::Dock, Mark::Crossing].iter().all(|one| map.marks().iter().filter(|mark| mark.0 == *one).count() == 1), "mapa {n}");
            // every place can be walked to
            let (mut seen, mut left) = (std::collections::HashSet::from([at]), vec![at]);
            while let Some(from) = left.pop() {
                for way in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let to = map.step(from, way);
                    if seen.insert(to) { left.push(to) }
                }
            }
            assert!(seen.len() * 100 >= counts[n] * 99, "mapa {n}: {} de {}", seen.len(), counts[n]);
        }
        counts.sort_unstable();
        println!("lugares {} a {}, no meio {}", counts[0], counts[63], counts[32]);
        for line in std::fs::read_to_string(format!("{dir}/feitos.txt")).unwrap().lines() {
            let w: Vec<&str> = line.split('\t').collect();
            let number = |n: usize| w[n].parse::<usize>().unwrap();
            let map = Map::new(std::fs::read(format!("{dir}/{}", w[0])).unwrap(), &kit).unwrap();
            let ids: Vec<usize> = w[1].split(',').map(|id| kit.villagers.iter().position(|one| one.id == id.parse().unwrap()).unwrap()).collect();
            let wishes = Wishes { name: w[2].into(), town: w[3].into(), birthday: (number(4) as u8, number(5) as u8), tent: (number(6), number(7)), villagers: ids.try_into().unwrap(), day: (number(8) as u16, number(9) as u8, number(10) as u8), clock: number(12) as u32, fruit: number(11) as u8, numbers: (0x31c4, 0x5a17) };
            let made = kit.save(&map, &wishes, None).unwrap();
            let want = std::fs::read(format!("{dir}/feito{}", w[0])).unwrap();
            let off: Vec<usize> = (0..SIZE).filter(|&n| made[n] != want[n]).collect();
            assert!(off.is_empty(), "{} diferentes, de {:x} a {:x}", off.len(), off[0], off[off.len() - 1]);
            // w/ the first day's things, and nothing but those besides
            let full = kit.save(&map, &wishes, Some(&mut 7)).unwrap();
            if let Ok(out) = std::env::var("OUT") { std::fs::write(format!("{out}/cidade{}.dat", w[0]), &full).unwrap() }
            let items: Vec<(u32, u32)> = (0..WIDE * HIGH).map(|n| (u32_at(&made, ITEMS + 4 * n), u32_at(&full, ITEMS + 4 * n))).filter(|(was, is)| was != is).collect();
            let count = |wanted: &dyn Fn(u32) -> bool| items.iter().filter(|(_, is)| wanted(*is)).count();
            assert_eq!((items.len(), count(&|is| (0x71..=0x79).contains(&is)), count(&|is| is >> 24 == 8), count(&|is| is == 0x8000_202A)), (35, 27, 4, 4));
            assert_eq!((count(&|is| is == 0x71 || is == 0x76), count(&|is| is == 0x72 || is == 0x77), count(&|is| is == 0x75)), (2, 5, 0));
            assert!(crate::save::Save::read(made).unwrap().residents()[0].name == w[2]);
        }
    }
}
