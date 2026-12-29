//! the launcher's pictures and new towns, made from a person's own title: it runs in here, by the interpreter, drawn by the CPU.
//! retratos inicio|vizinhos PART PARTS|retratos PART PARTS|fim, w/ /game.cci, /update.cia and a folder at hand (JOGO, ATUALIZACAO, PASTA)
mod data;
mod pictures;
mod mods;
mod checksum;
use data::{u16_at, u32_at, RECORD};
use std::collections::{BTreeMap, HashMap};
use zakuro_common::Screen;
use zakuro_core::services::hid::{InputState, PadState};
use zakuro_core::{Config, System};

/// the title's memory: the save as it's kept while it runs, the villagers in it, the table of them all, the list of the map's squares
const LIVE: u32 = 0x31F2_7080;
const SAVE: usize = 0x89B00;
const MOVED_IN: u32 = 0x31F5_0350;
const TABLE: u32 = 0x32F4_1FC0;
const SQUARES: u32 = 0x0094_F7A4;
/// the resident's looks and clothes in the save
const LOOKS: u32 = 0x31F2_7120;
const TITLE: &str = "0004000000086300";
/// frames from the kept scene on till the resident stands out of the tent, looking ahead
const SCENE: u32 = 246;
const STANDS: u32 = 576;
/// the resident's made of what the save says a little after this one, a change of looks up to here is seen
const DRESS: u32 = 278;
/// how many of the last frames are drawn, the title shows one a frame or two later
const DRAWN: u32 = 3;

struct Title { system: System, folder: String }

fn from(name: &str, other: &str) -> String { std::env::var(name).unwrap_or(other.into()) }

impl Title {
    fn new() -> Title {
        let folder = from("PASTA", "/f");
        // the launcher's numbers are of memory laid out as w/ these five as mods: the title's own, as they are
        let mut files = files();
        for own in ["Layout/selWin/cmn_slct_win.arc", "Layout/selWin/slct_win.arc", "Layout/Menu/time_bel_win.arc", "Layout/msgWin/msg_win.arc", "Layout/Title/opng_titl.arc"] {
            let path = format!("{folder}/data/mods/{TITLE}/romfs/{own}");
            std::fs::create_dir_all(path.rsplit_once('/').unwrap().0).unwrap();
            std::fs::write(path, files.get(own).unwrap()).unwrap();
        }
        let config = Config { clock: Some(3_990_513_600_000), update: Some(from("ATUALIZACAO", "/update.cia").into()), data_dir: Some(format!("{folder}/data").into()), ..Default::default() };
        zakuro_gpu::BLIND.store(true, std::sync::atomic::Ordering::Relaxed);
        Title { system: zakuro_core::loader::load(from("JOGO", "/game.cci"), config).expect("the title"), folder }
    }

    fn step(&mut self, buttons: u32, touch: Option<(u16, u16)>) {
        self.system.set_input(InputState { buttons: PadState::from_bits_truncate(buttons), touch, ..Default::default() });
        self.system.run_frame();
    }
    fn wait(&mut self, frames: u32) { (0..frames).for_each(|_| self.step(0, None)) }
    fn press(&mut self) { (0..6).for_each(|_| self.step(1, None)) }
    fn tap(&mut self, x: u16, y: u16) { (0..12).for_each(|i| self.step(0, (i < 6).then_some((x, y)))) }
    /// A every second; w/ a letter and Confirm for the title's keyboard, or w/o
    fn mash(&mut self, frames: std::ops::Range<u32>, types: bool) {
        for f in frames {
            let touch = match f % 600 { 100..=105 => Some((22, 101)), 200..=205 => Some((258, 223)), _ => None };
            self.step((f % 60 < 6) as u32, touch.filter(|_| types));
        }
    }
    /// A in rounds of 41 frames, a break of 4 after the first six
    fn on(&mut self, frames: std::ops::Range<u32>) {
        for f in frames {
            let down = if f < SCENE { f % 41 < 6 } else { f >= SCENE + 4 && (f - SCENE - 4) % 41 < 6 };
            self.step(down as u32, None);
        }
    }

    fn read(&mut self, at: u32, size: usize) -> Vec<u8> {
        let mut out = vec![0; size];
        self.system.memory.read_bytes(at, &mut out);
        out
    }
    fn text(&mut self, at: u32) -> String { self.read(at, 64).into_iter().take_while(|&c| c != 0).map(|c| c as char).collect() }
    fn keep(&mut self, name: &str) { let state = self.system.save_state().unwrap(); self.put(name, &state); }
    fn put(&self, name: &str, bytes: &[u8]) { std::fs::write(format!("{}/{name}", self.folder), bytes).unwrap(); }
    fn load(&mut self, state: &[u8]) { self.system.load_state(state).unwrap(); }
}

fn file(name: &str) -> Vec<u8> { std::fs::read(format!("{}/{name}", from("PASTA", "/f"))).unwrap_or_else(|e| panic!("{name}: {e}")) }
fn files() -> data::Files { data::Files::open(&from("JOGO", "/game.cci"), &from("ATUALIZACAO", "/update.cia")) }
/// how far it is, for who shows it
fn far(done: usize, of: usize) { eprintln!("feito {done} {of}"); }

/// from nothing to a town's name, its map, and then a town begun already: what the rest starts from
fn begin() {
    let folder = from("PASTA", "/f");
    let mut t = Title::new();
    t.wait(600);
    for part in 0..5 { t.mash(part * 500..(part + 1) * 500, false); far(part as usize + 1, 15); }
    t.wait(100);
    t.mash(0..900, true);
    t.wait(60);
    let table = t.read(TABLE, 0x22 * 399);
    assert_eq!(&table[10..13], b"ant", "the villagers aren't where they should be");
    t.put("tabela", &table);
    t.wait(4);
    t.keep("nome");
    far(7, 15);
    t.tap(22, 101);
    t.wait(20);
    t.tap(258, 223);
    t.wait(30);
    for part in 0..5 {
        t.mash(part * 180..(part + 1) * 180, false);
        if part < 4 { t.wait(4); }
    }
    let mut pages = Vec::new();
    for n in include_str!("../data/pages.txt").split_whitespace().map(|n| u32::from_str_radix(n, 16).unwrap()) {
        pages.extend(n.to_le_bytes());
        pages.extend(t.read(n << 12, 0x1000));
    }
    t.put("paginas", &pages);
    let mut at = SQUARES;
    let mut named = |at: u32| { let p = u32_at(&t.read(at, 4), 0); t.text(p).strip_prefix("grd_").map(str::to_owned) };
    while named(at - 4).is_some() { at -= 4; }
    let squares: Vec<String> = (0..).map_while(|i| named(at + i * 4)).collect();
    t.put("quadras", squares.join("\n").as_bytes());
    t.wait(10);
    t.tap(255, 224);
    t.wait(120);
    // what a mayor's first days change in a save, a few KiB of numbers, over the one the title has just begun
    let live = t.read(LIVE, SAVE);
    let mut change = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(&include_bytes!("../data/model.z")[..]), &mut change).unwrap();
    for (c, l) in change.iter_mut().zip(&live) { *c ^= l; }
    checksum::seal(&mut change[..SAVE]);
    t.put("modelo", &change);
    drop(t);
    far(9, 15);
    let saves = format!("{folder}/data/user/savedata/{TITLE}");
    std::fs::create_dir_all(&saves).unwrap();
    std::fs::write(format!("{saves}/garden_plus.dat"), &change[..SAVE]).unwrap();
    std::fs::write(format!("{saves}/friend1.dat"), &change[SAVE..]).unwrap();
    std::fs::write(format!("{saves}/updated.dat"), [0; 40]).unwrap();
    std::fs::write(format!("{saves}.format"), FORMAT).unwrap();
    let mut t = Title::new();
    t.wait(700);
    for part in 0..10 {
        for _ in 0..6 { t.press(); t.wait(35); }
        if part < 9 { t.wait(4); }
        if part % 2 == 1 { far(10 + part / 2, 15); }
    }
    t.on(0..SCENE);
    t.on(SCENE..DRESS);
    t.keep("cena");
    far(15, 15);
}
const FORMAT: [u8; 16] = [0, 0, 4, 0, 1, 0, 0, 0, 16, 0, 0, 0, 1, 0, 0, 0];

/// the villagers a town may begin w/, five at a time of as many manners, and how the title has each move in
fn villagers(part: usize, parts: usize) {
    let (table, state) = (file("tabela"), file("nome"));
    let row = |i: usize| &table[0x22 * i..][..0x22];
    let mut left: Vec<Vec<usize>> = [0, 1, 2, 4, 5, 6].map(|k| (0..399).filter(|&i| row(i)[0x1C] == k << 4 && row(i)[0x1F] & 4 != 0).collect()).into();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    while left.iter().any(|l| !l.is_empty()) {
        left.sort_by_key(|l| std::cmp::Reverse(l.len()));
        groups.push(left[..5].iter_mut().filter_map(Vec::pop).collect());
    }
    let mine: Vec<_> = groups.iter().skip(part).step_by(parts).collect();
    let (mut t, mut out) = (Title::new(), Vec::new());
    for (n, group) in mine.iter().enumerate() {
        t.load(&state);
        let mut only = table.clone();
        for i in (0..399).filter(|i| !group.contains(i)) { only[0x22 * i + 0x1F] &= !4; }
        t.system.memory.write_bytes(TABLE, &only);
        t.tap(22, 101);
        t.wait(20);
        t.tap(258, 223);
        t.wait(30);
        for _ in 0..6 { t.press(); t.wait(40); }
        for i in 0..5 {
            let record = t.read(MOVED_IN + i * RECORD as u32, RECORD);
            if group.contains(&(u16_at(&record, 0) as usize)) { out.extend(record); }
        }
        far(n + 1, mine.len());
    }
    t.put(&format!("v{part}"), &out);
}

fn wanted() -> impl Iterator<Item = (&'static str, &'static str)> { include_str!("../data/portraits.txt").lines().filter_map(|l| l.split_once('=')) }

fn pictures(part: usize, parts: usize) {
    let state = file("cena");
    let mine: Vec<_> = wanted().skip(part).step_by(parts).collect();
    let (mut t, mut out) = (Title::new(), Vec::new());
    for (n, (name, looks)) in mine.iter().enumerate() {
        t.load(&state);
        // the shirt of all of them, then what's this one's own
        t.system.memory.write_bytes(LOOKS + 0x12, &[0xD9, 0x24, 0, 0]);
        for one in looks.split(',') {
            let (at, bytes) = one.split_once(':').unwrap();
            let at = at.strip_prefix("0x").map_or_else(|| at.parse().unwrap(), |hex| u32::from_str_radix(hex, 16).unwrap());
            let bytes: Vec<u8> = (0..bytes.len() / 2).map(|i| u8::from_str_radix(&bytes[i * 2..][..2], 16).unwrap()).collect();
            t.system.memory.write_bytes(LOOKS + at, &bytes);
        }
        t.on(DRESS..STANDS - DRAWN);
        // clothes reach further down than one picture does
        let tall = name.len() > 4;
        let here = if tall { t.system.save_state().unwrap() } else { Vec::new() };
        let mut picture: Vec<u8> = Vec::new();
        for (from, skip) in [(124.0, 0), (104.0, 180)].into_iter().take(1 + tall as usize) {
            if skip > 0 { t.load(&here); }
            *zakuro_gpu::CLOSER.lock().unwrap() = Some([3.0, 3.2, from, 125.0]);
            zakuro_gpu::BLIND.store(false, std::sync::atomic::Ordering::Relaxed);
            t.on(STANDS - DRAWN..STANDS);
            zakuro_gpu::BLIND.store(true, std::sync::atomic::Ordering::Relaxed);
            *zakuro_gpu::CLOSER.lock().unwrap() = None;
            let seen = t.system.read_screen(Screen::Top);
            for y in skip..240 { for x in 6..6 + pictures::WIDE { picture.extend(&seen[(y * 400 + x) * 4..][..3]); } }
        }
        out.push(name.len() as u8);
        out.extend(name.bytes());
        out.extend((picture.len() as u32).to_le_bytes());
        out.extend(picture);
        far(n + 1, mine.len());
    }
    t.put(&format!("r{part}"), &out);
}

fn finish() {
    let folder = from("PASTA", "/f");
    let mut shots: pictures::Shots = HashMap::new();
    let mut records = BTreeMap::new();
    for n in (0..).take_while(|n| std::path::Path::new(&format!("{folder}/v{n}")).exists()) {
        for r in file(&format!("v{n}")).chunks_exact(RECORD) { records.entry(u16_at(r, 0)).or_insert_with(|| r.to_vec()); }
    }
    for n in (0..).take_while(|n| std::path::Path::new(&format!("{folder}/r{n}")).exists()) {
        let (all, mut at) = (file(&format!("r{n}")), 0);
        while at < all.len() {
            let name = all[at] as usize;
            let size = u32_at(&all, at + 1 + name) as usize;
            shots.insert(String::from_utf8_lossy(&all[at + 1..][..name]).into_owned(), all[at + 5 + name..][..size].to_vec());
            at += 5 + name + size;
        }
    }
    let order: Vec<String> = wanted().map(|(n, _)| n.to_owned()).collect();
    assert_eq!((records.len(), shots.len()), (278, order.len()));
    let model = file("modelo");
    let squares: Vec<String> = String::from_utf8(file("quadras")).unwrap().lines().map(str::to_owned).collect();
    let put = |name: &str, bytes: Vec<u8>| { eprintln!("{name} {}", bytes.len()); std::fs::write(format!("{folder}/{name}"), bytes).unwrap() };
    put("town.bin", data::town(&mut files(), &file("paginas"), &model[..SAVE], &model[SAVE..], &FORMAT, &file("tabela"), &records, &squares));
    put("mods.bin", mods::pack(&mut files()));
    put("looks.bin", pictures::looks_bin(&shots));
    put("wear.bin", pictures::wear_bin(&shots, &order));
}

pub fn run() -> i32 {
    // many of these run at a time, beside a compiler on each core: more threads only wait for each other
    if std::env::var_os("RAYON_NUM_THREADS").is_none() {
        std::env::set_var("RAYON_NUM_THREADS", "2");
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| words[i].parse().unwrap();
    match words[0].as_str() {
        "inicio" => begin(),
        "vizinhos" => villagers(number(1), number(2)),
        "retratos" => pictures(number(1), number(2)),
        "fim" => finish(),
        "mods" => std::fs::write(format!("{}/mods.bin", from("PASTA", "/f")), mods::pack(&mut files())).unwrap(),
        _ => return 2,
    }
    0
}

#[cfg(target_os = "wasi")]
#[no_mangle]
pub extern "C" fn __main_void() -> i32 { run() }

/// what the windows program is linked from by zig
#[cfg(windows)]
#[no_mangle]
pub extern "C" fn retratos_main() -> i32 { run() }
