//! the menu b4 the game on the console itself: the window, the controls, the font and the network behind `launcher`
use crate::calls::Calls;
use crate::canvas::Canvas;
use crate::input::nx;
use crate::launcher::{newer, repository, Key, Launcher, Outcome};
use crate::modes::{Modes, FILE};
use crate::portrait::Portraits;
use crate::profiles::Shelf;
use crate::town::{Draw, Kit, BLOCK, DRAW, LIVE, SEEDS};
use crate::words::{self, tf};
use crate::{nx_alive, nx_input, nx_keyboard, nx_stamp, say, DIR, VERSION};
use recomp_abi::{Library, Linked};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

extern "C" {
    fn nx_menu_open(docked: i32) -> i32;
    fn nx_tongue(out: *mut u8);
    fn nx_docked() -> i32;
    fn nx_menu_show(pixels: *const u8);
    fn nx_sleep(ns: u64);
    fn nx_font(out: *mut u8, room: usize) -> usize;
    fn nx_fetch(url: *const std::ffi::c_char, out: *mut std::ffi::c_char, size: usize) -> isize;
}

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// the profile being played, `user` and the kept states are in it
pub fn folder() -> &'static Path {
    FOLDER.get().map_or(Path::new(DIR), |folder| folder)
}

fn stamp() -> String {
    let mut out = [0u8; 32];
    // SAFETY: the array's own size
    unsafe { nx_stamp(out.as_mut_ptr().cast(), out.len()) }
    std::ffi::CStr::from_bytes_until_nul(&out).map_or_else(|_| "sem-hora".into(), |stamp| stamp.to_string_lossy().into_owned())
}

pub fn font() -> Option<&'static [u8]> {
    static KEPT: OnceLock<Option<&'static [u8]>> = OnceLock::new();
    // SAFETY: once for the size, then into as much room
    *KEPT.get_or_init(|| unsafe {
        let size = nx_font(std::ptr::null_mut(), 0);
        let mut bytes = vec![0u8; size];
        (size > 0 && nx_font(bytes.as_mut_ptr(), size) == size).then(|| &*bytes.leak())
    })
}

/// how much of a town the title's map maker fills in, from LIVE on
const DRAWN: usize = 0x89B00;

/// what new towns are made of, and the title's own function that draws a map, run on its own w/ nothing of the game up
fn maker(code: Linked) -> Result<(Kit, Draw), String> {
    let kit = Kit::new(include_bytes!("town.bin"))?;
    let library = Library::linked(&code)?;
    let pages: Vec<_> = kit.pages().collect();
    let draw = move |slot: u32, seed: u32| {
        let start = std::time::Instant::now();
        let mut calls = Calls::new(&library, pages.iter().cloned(), None);
        calls.write(SEEDS + slot * 4, &seed.to_le_bytes());
        let done = calls.call(DRAW, &[BLOCK, slot]);
        say(&format!("mapa {slot} de {seed:08x}: {done:?} em {:.1?}", start.elapsed()));
        if done? != 1 {
            return Err("o jogo não fez o mapa".into());
        }
        let mut town = vec![0; DRAWN];
        calls.read(LIVE, &mut town);
        Ok(town)
    };
    Ok((kit, Box::new(draw)))
}

/// the console's keyboard, none if it was closed w/o an answer
fn ask(guide: &str, text: &str) -> Option<String> {
    let (guide, text) = (std::ffi::CString::new(guide).ok()?, std::ffi::CString::new(text).ok()?);
    let mut out = [0u8; 64];
    // SAFETY: our own strings, and as much room as told
    if unsafe { nx_keyboard(guide.as_ptr(), text.as_ptr(), 8, out.as_mut_ptr().cast(), out.len()) } == 0 {
        return None;
    }
    Some(std::ffi::CStr::from_bytes_until_nul(&out).ok()?.to_string_lossy().into_owned())
}

/// a start for the menu's dice that's another each time
fn luck() -> u64 {
    // SAFETY: a plain register, counts since the console's start
    let ticks: u64 = unsafe {
        let ticks;
        std::arch::asm!("mrs {}, cntpct_el0", out(reg) ticks);
        ticks
    };
    stamp().bytes().fold(ticks ^ 0xCBF2_9CE4_8422_2325, |all, byte| (all ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)) | 1
}

/// what there is to say about a newer port
fn news() -> String {
    let Ok(text) = std::fs::read_to_string(format!("{DIR}/atualizacoes.txt")) else {
        return tf("Você tem a versão {0}. O projeto ainda não está no GitHub. Quando estiver, é só gravar dono/repositorio no arquivo atualizacoes.txt, na pasta do jogo.", &[&VERSION]);
    };
    let Some(place) = repository(&text) else {
        return "O arquivo atualizacoes.txt precisa ter só dono/repositorio.".into();
    };
    let url = std::ffi::CString::new(format!("https://api.github.com/repos/{place}/releases/latest")).unwrap();
    let mut out = vec![0u8; 512 << 10];
    // SAFETY: our own string and as much room as told
    let size = unsafe { nx_fetch(url.as_ptr(), out.as_mut_ptr().cast(), out.len()) };
    if size < 0 {
        return tf("Não consegui falar com o GitHub (erro {0}). Veja se o console está na internet.", &[&-size]);
    }
    match newer(&String::from_utf8_lossy(&out[..size as usize]), VERSION) {
        Ok((tag, true)) => tf("Há uma versão nova: {0}. Você tem a {1}. Ela está em github.com/{2}", &[&tag, &VERSION, &place]),
        Ok((tag, false)) => tf("Você já tem a versão mais nova. A do GitHub é {0}, a sua é {1}.", &[&tag, &VERSION]),
        Err(error) => tf("Não deu para saber: {0}.", &[&error]),
    }
}

/// buttons and finger into one press at a time, a held direction goes on
#[derive(Default)]
struct Presses {
    before: u64,
    held: u32,
    /// a finger that's down: where it came down, where it is, and if it has moved
    finger: Option<((i32, i32), (i32, i32), bool)>,
}

impl Presses {
    /// a finger that's already down does nothing till it's lifted
    fn ignore(&mut self) {
        if let Some(finger) = &mut self.finger {
            finger.2 = true;
        }
    }

    /// the keys of this frame, where a finger was lifted w/o having moved, and how far one moved down
    fn read(&mut self) -> (Option<Key>, Option<(i32, i32)>, i32) {
        let (mut held, mut sticks, mut finger) = (0u64, [0i32; 4], [0i32; 2]);
        // SAFETY: the arrays are the sizes nx_input fills
        unsafe { nx_input(&mut held, sticks.as_mut_ptr(), finger.as_mut_ptr()) }
        for (axis, less, more) in [(sticks[0], nx::LEFT, nx::RIGHT), (sticks[1], nx::DOWN, nx::UP)] {
            held |= if axis < -18000 { less } else if axis > 18000 { more } else { 0 };
        }
        let ways = held & (nx::UP | nx::DOWN | nx::LEFT | nx::RIGHT | nx::L | nx::R);
        self.held = if ways != 0 && ways == self.before & (nx::UP | nx::DOWN | nx::LEFT | nx::RIGHT | nx::L | nx::R) { self.held + 1 } else { 0 };
        let again = if self.held >= 24 && self.held % 6 == 0 { ways } else { 0 };
        let pressed = held & !self.before | again;
        self.before = held;
        let keys = [(nx::A, Key::A), (nx::PLUS, Key::Plus), (nx::X, Key::X), (nx::Y, Key::Y), (nx::ZL, Key::ZL), (nx::ZR, Key::ZR), (nx::B, Key::B), (nx::UP, Key::Up), (nx::DOWN, Key::Down), (nx::LEFT, Key::Left), (nx::RIGHT, Key::Right), (nx::L, Key::L), (nx::R, Key::R)];
        let key = keys.into_iter().find(|&(bit, _)| pressed & bit != 0).map(|(_, key)| key);
        let (mut tap, mut moved) = (None, 0);
        self.finger = match (finger[0] >= 0).then_some((finger[0], finger[1])) {
            Some(at) => {
                let (from, last, far) = self.finger.unwrap_or((at, at, false));
                let far = far || (at.0 - from.0).abs() + (at.1 - from.1).abs() > 16;
                if far {
                    moved = at.1 - last.1;
                }
                Some((from, at, far))
            }
            None => {
                tap = self.finger.filter(|finger| !finger.2).map(|finger| finger.0);
                None
            }
        };
        (key, tap, moved)
    }
}

/// the menu; its window's last picture stays till OpenGL's start or the program's end closes it
pub struct Home(Option<(Launcher, Canvas)>);

impl Home {
    /// whose game to play, none to leave
    pub fn choose(code: Linked) -> Option<Home> {
        let canvas = font().ok_or("o console nao deu a fonte".to_owned()).and_then(Canvas::new);
        let canvas = match canvas {
            Ok(canvas) => canvas,
            Err(error) => {
                say(&format!("sem menu, direto ao perfil 1: {error}"));
                return Some(Home(None));
            }
        };
        let tongue_file = format!("{DIR}/{}", words::FILE);
        let mut console = [0u8; 8];
        // SAFETY: eight bytes
        unsafe { nx_tongue(console.as_mut_ptr()) }
        let console = String::from_utf8_lossy(&console).trim_end_matches('\0').to_owned();
        words::speak(words::pick(std::fs::read_to_string(&tongue_file).ok().as_deref(), &console));
        let mut tongue = words::now();
        say(&format!("idioma do menu: {}, do console: {console}", words::TONGUES[tongue].0));
        let portraits = Portraits::new(include_bytes!("looks.bin"), include_bytes!("wear.bin")).map_err(|error| say(&format!("menu sem retratos: {error}"))).ok();
        let kept = format!("{DIR}/perfil.txt");
        let last = std::fs::read_to_string(&kept).ok().and_then(|text| text.trim().parse().ok());
        let maker = maker(code).map_err(|error| say(&format!("menu sem o assistente: {error}"))).ok();
        let mut menu = Launcher::new(Shelf::new(DIR), portraits, VERSION, last, maker, luck());
        // SAFETY: the console is still up here
        let mut docked = unsafe { nx_docked() };
        let tall = unsafe { nx_menu_open(docked) };
        if tall == 0 {
            say("sem menu, direto ao perfil 1: a janela nao abriu");
            return Some(Home(None));
        }
        let mut canvas = canvas;
        canvas.fit(tall);
        (menu.modes, menu.docked) = (Modes::read(DIR), docked != 0);
        let mut kept_modes = menu.modes;
        say(&format!("menu aberto, janela {}x{tall}", tall * 16 / 9));
        let mut home = Home(Some((menu, canvas)));
        let (menu, canvas) = home.0.as_mut()?;
        let mut presses = Presses::default();
        // what's held since b4 the menu isn't for it
        presses.read();
        presses.ignore();
        loop {
            // SAFETY: plain calls
            if unsafe { nx_alive() } == 0 {
                return None;
            }
            // onto the dock or off it: the window's other size
            // SAFETY: plain calls, the picture is made as large as the window right after
            if docked != unsafe { nx_docked() } {
                docked = 1 - docked;
                let tall = unsafe { nx_menu_open(docked) };
                if tall == 0 {
                    say("menu: a janela nao abriu de novo, direto ao jogo");
                    return Some(Home(None));
                }
                canvas.fit(tall);
                menu.moved(docked != 0);
                say(&format!("menu: janela {}x{tall}", tall * 16 / 9));
            }
            let (key, tap, moved) = presses.read();
            if moved != 0 {
                menu.drag(moved);
            }
            let outcome = key.and_then(|key| menu.key(key, &stamp())).or_else(|| tap.and_then(|at| menu.tap(at, &stamp())));
            if menu.modes != kept_modes {
                kept_modes = menu.modes;
                let _ = std::fs::write(format!("{DIR}/{FILE}"), kept_modes.text());
            }
            if words::now() != tongue {
                tongue = words::now();
                let _ = std::fs::write(&tongue_file, words::TONGUES[tongue].0);
            }
            match outcome {
                Some(Outcome::Leave) => return None,
                Some(Outcome::Look) => {
                    menu.draw(canvas);
                    unsafe { nx_menu_show(canvas.pixels.as_ptr()) }
                    menu.say(news());
                    // the finger or button that asked is long up
                    presses = Presses { before: !0, ..Presses::default() };
                }
                Some(Outcome::Type(guide, text)) => {
                    menu.typed(ask(guide, &text));
                    // the buttons that closed the keyboard aren't for the menu
                    presses = Presses { before: !0, ..Presses::default() };
                }
                Some(Outcome::Play(profile)) => {
                    let number = profile.number.map_or(String::new(), |number| number.to_string());
                    let _ = std::fs::write(&kept, number);
                    let _ = std::fs::create_dir_all(profile.user());
                    let _ = FOLDER.set(profile.dir);
                    menu.draw_loading(canvas);
                    unsafe { nx_menu_show(canvas.pixels.as_ptr()) }
                    return Some(home);
                }
                None => {}
            }
            if menu.stale() {
                menu.draw(canvas);
                // SAFETY: the picture is the window's size
                unsafe { nx_menu_show(canvas.pixels.as_ptr()) }
            } else {
                unsafe { nx_sleep(16_000_000) }
            }
        }
    }

    /// says it in the menu's window till a button is pressed
    pub fn trouble(&mut self, text: &str) {
        let Some((menu, canvas)) = &mut self.0 else { return };
        menu.say(text);
        menu.draw(canvas);
        unsafe { nx_menu_show(canvas.pixels.as_ptr()) }
        let mut presses = Presses { before: !0, ..Presses::default() };
        while unsafe { nx_alive() } != 0 && matches!(presses.read(), (None, None, _)) {
            unsafe { nx_sleep(16_000_000) }
        }
    }
}
