//! what the launcher's new town takes straight out of the title's files: names, photos, the map's squares and marks
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};

pub fn u16_at(b: &[u8], at: usize) -> u16 { u16::from_le_bytes([b[at], b[at + 1]]) }
pub fn u32_at(b: &[u8], at: usize) -> u32 { u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) }
fn u64_at(b: &[u8], at: usize) -> u64 { u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) }
fn wide(b: &[u8]) -> String { char::decode_utf16(b.chunks_exact(2).map(|c| u16_at(c, 0))).map(|c| c.unwrap_or('?')).collect() }

/// both games' files by name, the update's in place of the base's
pub struct Files { from: [std::fs::File; 2], list: HashMap<String, (usize, u64, usize)> }

impl Files {
    pub fn open(cci: &str, cia: &str) -> Files {
        let mut files = Files { from: [std::fs::File::open(cci).unwrap(), std::fs::File::open(cia).unwrap()], list: HashMap::new() };
        let head = files.at(0, 0, 0x200);
        files.read(0, u32_at(&head, 0x120) as u64 * 0x200);
        let head = files.at(1, 0, 0x20);
        let round = |at: usize| (u32_at(&head, at) as u64 + 63) & !63;
        files.read(1, round(0) + round(8) + round(12) + round(16));
        files
    }

    fn at(&mut self, which: usize, at: u64, size: usize) -> Vec<u8> {
        let mut out = vec![0; size];
        self.from[which].seek(SeekFrom::Start(at)).unwrap();
        self.from[which].read_exact(&mut out).unwrap();
        out
    }

    fn read(&mut self, which: usize, ncch: u64) {
        let head = self.at(which, ncch, 0x200);
        let base = ncch + u32_at(&head, 0x1B0) as u64 * 0x200 + 0x1000;
        let head = self.at(which, base, 0x28);
        let word = |i: usize| u32_at(&head, i * 4);
        let dirs = self.at(which, base + word(3) as u64, word(4) as usize);
        let files = self.at(which, base + word(7) as u64, word(8) as usize);
        let data = base + word(9) as u64;
        let mut todo = vec![(0usize, String::new())];
        while let Some((dir, path)) = todo.pop() {
            let mut file = u32_at(&dirs, dir + 12);
            while file != u32::MAX {
                let f = file as usize;
                let name = wide(&files[f + 32..][..u32_at(&files, f + 28) as usize]);
                self.list.insert(format!("{path}{name}"), (which, data + u64_at(&files, f + 8), u64_at(&files, f + 16) as usize));
                file = u32_at(&files, f + 4);
            }
            let mut child = u32_at(&dirs, dir + 8);
            while child != u32::MAX {
                let c = child as usize;
                todo.push((c, format!("{path}{}/", wide(&dirs[c + 24..][..u32_at(&dirs, c + 20) as usize]))));
                child = u32_at(&dirs, c + 4);
            }
        }
    }

    pub fn get(&mut self, name: &str) -> Option<Vec<u8>> {
        let (which, at, size) = *self.list.get(name)?;
        Some(self.at(which, at, size))
    }
}

/// the files in a darc, by their last name
pub fn darc(d: &[u8]) -> HashMap<String, &[u8]> {
    assert_eq!(&d[..4], b"darc");
    let table = u32_at(d, 0x10) as usize;
    let count = u32_at(d, table + 8) as usize;
    let names = table + count * 12;
    (1..count).filter(|i| d[table + i * 12 + 3] == 0).map(|i| {
        let entry = table + i * 12;
        let at = names + (u32_at(d, entry) & 0xFF_FFFF) as usize;
        let end = (at..).step_by(2).find(|&e| u16_at(d, e) == 0).unwrap();
        (wide(&d[at..end]), &d[u32_at(d, entry + 4) as usize..][..u32_at(d, entry + 8) as usize])
    }).collect()
}

/// 4x4 pixels of ETC1
fn block(q: u64) -> [[[u8; 3]; 4]; 4] {
    const MOD: [[i32; 2]; 8] = [[2, 8], [5, 17], [9, 29], [13, 42], [18, 60], [24, 80], [33, 106], [47, 183]];
    let table = [(q >> 37 & 7) as usize, (q >> 34 & 7) as usize];
    let colours = [56, 48, 40].map(|k| {
        let v = (q >> k & 255) as i32;
        if q >> 33 & 1 == 1 {
            let (a, d) = (v >> 3, v & 7);
            let b = a + if d > 3 { d - 8 } else { d };
            [a << 3 | a >> 2, (b & 31) << 3 | (b & 31) >> 2]
        } else { [(v >> 4) * 17, (v & 15) * 17] }
    });
    let mut out = [[[0; 3]; 4]; 4];
    for x in 0..4 { for y in 0..4 {
        let i = x * 4 + y;
        let side = ((if q >> 32 & 1 == 1 { y } else { x }) > 1) as usize;
        let m = MOD[table[side]][(q >> i & 1) as usize] * if q >> (16 + i) & 1 == 1 { -1 } else { 1 };
        out[y][x] = colours.map(|c| (c[side] + m).clamp(0, 255) as u8);
    } }
    out
}

/// a picture of ETC1, w/ alpha when it has some
fn etc(p: &[u8], width: usize, height: usize, alpha: bool) -> Vec<[u8; 4]> {
    let mut out = vec![[0, 0, 0, 255]; width * height];
    let mut words = p.chunks_exact(8).map(|c| u64_at(c, 0));
    for ty in (0..height).step_by(8) { for tx in (0..width).step_by(8) { for (by, bx) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
        let a = if alpha { words.next().unwrap() } else { u64::MAX };
        let colours = block(words.next().unwrap());
        for i in 0..16 {
            let [r, g, b] = colours[i % 4][i / 4];
            out[(ty + by + i % 4) * width + tx + bx + i / 4] = [r, g, b, (a >> (4 * i) & 15) as u8 * 17];
        }
    } } }
    out
}

/// a bclim: its width, height, format, and what's in it
fn clim(d: &[u8]) -> (usize, usize, u32, &[u8]) {
    let head = (0..d.len() - 4).rev().find(|&i| &d[i..i + 4] == b"CLIM").unwrap();
    let image = (head..).find(|&i| &d[i..i + 4] == b"imag").unwrap();
    (u16_at(d, image + 8) as usize, u16_at(d, image + 10) as usize, u32_at(d, image + 12), &d[..head])
}

fn picture(d: &[u8]) -> (usize, usize, Vec<[u8; 4]>) {
    let (w, h, format, p) = clim(d);
    let (wide, high) = (w.next_power_of_two().max(8), h.next_power_of_two().max(8));
    let all = match format {
        10 | 11 => etc(p, wide, high, format == 11),
        0..=9 | 12 | 13 => {
            let bits = [8, 8, 8, 16, 16, 16, 24, 16, 16, 32, 0, 0, 4, 4][format as usize];
            let mut out = vec![[0; 4]; wide * high];
            for t in 0..wide * high {
                let (mut x, mut y) = (0, 0);
                for b in 0..3 { x |= (t % 64 >> (2 * b) & 1) << b; y |= (t % 64 >> (2 * b + 1) & 1) << b; }
                x += t / 64 % (wide / 8) * 8;
                y += t / 64 / (wide / 8) * 8;
                let v = match bits {
                    4 => (p[t / 2] >> (4 * (t % 2)) & 15) as u32,
                    _ => p[t * bits / 8..][..bits / 8].iter().rev().fold(0, |v, &b| v << 8 | b as u32),
                };
                let part = |from: u32, most: u32| ((v >> from & most) * 255 / most) as u8;
                let grey = |g: u8, a: u8| [g, g, g, a];
                out[y * wide + x] = match format {
                    0 => grey(part(0, 255), 255),
                    1 => grey(255, part(0, 255)),
                    2 => grey(part(4, 15), part(0, 15)),
                    3 => grey(part(8, 255), part(0, 255)),
                    5 => [part(11, 31), part(5, 63), part(0, 31), 255],
                    6 => [part(16, 255), part(8, 255), part(0, 255), 255],
                    7 => [part(11, 31), part(6, 31), part(1, 31), part(0, 1)],
                    8 => [part(12, 15), part(8, 15), part(4, 15), part(0, 15)],
                    9 => [part(24, 255), part(16, 255), part(8, 255), part(0, 255)],
                    12 => grey(part(0, 15), 255),
                    13 => grey(255, part(0, 15)),
                    _ => panic!("a picture of kind {format}"),
                };
            }
            out
        }
        other => panic!("a picture of kind {other}"),
    };
    (w, h, (0..h).flat_map(|y| all[y * wide..][..w].iter().copied()).collect())
}

/// the names out of the first of a umsbt's parts, by label
fn names(d: &[u8]) -> HashMap<String, String> {
    let start = d.windows(8).position(|w| w == b"MsgStdBn").unwrap();
    let d = &d[start..];
    let (mut labels, mut texts, mut at) = (Vec::new(), Vec::new(), 0x20);
    while at + 16 <= d.len() && (labels.is_empty() || texts.is_empty()) {
        let size = u32_at(d, at + 4) as usize;
        let b = &d[at + 16..][..size];
        match &d[at..at + 4] {
            b"LBL1" => for group in 0..u32_at(b, 0) as usize {
                let mut o = u32_at(b, 8 + 8 * group) as usize;
                for _ in 0..u32_at(b, 4 + 8 * group) {
                    let l = b[o] as usize;
                    labels.push((String::from_utf8_lossy(&b[o + 1..][..l]).into_owned(), u32_at(b, o + 1 + l) as usize));
                    o += l + 5;
                }
            },
            b"TXT2" => {
                let count = u32_at(b, 0) as usize;
                let place = |i: usize| if i < count { u32_at(b, 4 + 4 * i) as usize } else { size };
                texts = (0..count).map(|i| {
                    let mut left = wide(&b[place(i)..place(i + 1)]).chars().collect::<Vec<_>>().into_iter();
                    let mut out = String::new();
                    while let Some(c) = left.next() {
                        match c { '\u{e}' => { left.nth(2); } '\0' => {} c => out.push(c) }
                    }
                    out
                }).collect();
            }
            _ => {}
        }
        at += 16 + (size + 15 & !15);
    }
    labels.into_iter().map(|(label, i)| (label, texts[i].clone())).collect()
}

const VILLAGERS: usize = 399;
pub const RECORD: usize = 0x2518;

/// town.bin. table: the villagers' as the title has it in memory; records: each one's as it moves in; squares: the map's names
pub fn town(files: &mut Files, pages: &[u8], template: &[u8], friends: &[u8], format: &[u8], table: &[u8], records: &std::collections::BTreeMap<u16, Vec<u8>>, squares: &[String]) -> Vec<u8> {
    let kinds: HashMap<&str, &str> = include_str!("../dados/especies.txt").lines().filter_map(|l| l.split_once(' ')).collect();
    let row = |k: usize| &table[0x22 * k..][..0x22];
    let code = |k: usize| String::from_utf8_lossy(&row(k)[10..15]).into_owned();
    let named = names(&files.get("Script/Str/STR_NNpc_name.umsbt").unwrap());

    let base = records.values().next().unwrap();
    let differ: Vec<usize> = (0..RECORD).filter(|&i| records.values().any(|r| r[i] != base[i])).collect();
    let mut people = Vec::new();
    for n in [records.len(), differ.len()].into_iter().chain(differ.iter().copied()) { people.extend((n as u16).to_le_bytes()); }
    people.extend(base);
    for (&k, record) in records {
        let code = code(k as usize);
        let (name, kind, manner) = (&named[&code], kinds[&code[..3]], row(k as usize)[0x1C] >> 4);
        assert!(!name.is_empty() && record[2] == manner && u16_at(record, 0) == k, "{k} {name}");
        people.extend(k.to_le_bytes());
        people.extend([manner, name.len() as u8, kind.len() as u8]);
        people.extend(name.bytes().chain(kind.bytes()));
        people.extend(differ.iter().map(|&i| record[i]));
    }

    let ground = files.get("Bg/Data/grd_jmp.bin").unwrap();
    let cells = || ground.chunks_exact(10).take(174 * 256);
    let ground: Vec<u8> = cells().map(|c| c[8] & 0x3F).chain(cells().map(|c| c[0] & 31)).collect();

    let map = files.get("Layout/Menu/map_village.arc").unwrap();
    let map = darc(&map);
    let mut tiles = Vec::new();
    for name in squares.iter().take(174) {
        let mut tile = vec![[116u8, 188, 72]; 64 * 64];
        if let Some(d) = map.get(&format!("grd_{name}.bclim")).or_else(|| map.get(&format!("grd_{name}_s.bclim"))) {
            let (w, h, p) = picture(d);
            for y in 0..h { for x in 0..w { let [r, g, b, _] = p[y * w + x]; tile[(64 - h + y) * 64 + x] = [r, g, b]; } }
        }
        tiles.extend(tile.into_iter().flatten());
    }
    // the marks of the title's own map: house, Re-Tail, hall, station, tree, own house, bridge, dock, crossing
    let mut marks = Vec::new();
    for (sheet, which) in [("tc_mpi_A_00", &[2, 3, 4, 7, 11, 0][..]), ("tc_mpi_B_00", &[0, 1, 2][..])] {
        let (w, _, p) = picture(map[&format!("{sheet}.bclim")]);
        for n in which { for y in 0..16 { marks.extend(p[(n / 4 * 16 + y) * w + n % 4 * 16..][..16].iter().flatten()); } }
    }
    let mut photos = Vec::new();
    for k in 0..VILLAGERS {
        match files.get(&format!("Item/Model/brm_{}.bcres", code(k))) {
            Some(d) => photos.extend(etc(&d[d.len() - 4096..], 64, 64, true).into_iter().flatten()),
            None => photos.extend([0; 64 * 64 * 4]),
        }
    }
    let faces = (0..VILLAGERS).map(|k| named[&code(k)].as_str()).collect::<Vec<_>>().join("\n");

    let parts: [&[u8]; 10] = [pages, template, &people, &ground, &tiles, friends, format, &marks, &photos, faces.as_bytes()];
    let mut out = b"TOWN".to_vec();
    out.extend((parts.len() as u32).to_le_bytes());
    for p in parts { out.extend((p.len() as u32).to_le_bytes()); }
    for p in parts { out.extend(p); }
    out
}
