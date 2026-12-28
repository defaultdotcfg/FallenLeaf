//! ACNL on Switch, step 1: Zakuro's core with the recompiled code linked in,
//! run without a picture to see that it boots and how fast it goes.

use std::ffi::c_void;
use std::io::Write;
use std::ptr::addr_of;
use std::time::{Duration, Instant};

use zakuro_core::recompiled::Linked;
use zakuro_core::services::hid::{InputState, PadState};
use zakuro_core::room::{Polled, Transport};
use zakuro_core::services::nfc::Amiibo;
use zakuro_core::{Config, FrameOutcome};
use zakuro_common::Screen;

const DIR: &str = "sdmc:/switch/acnl";
/// what the port is called to the player and on GitHub
const VERSION: &str = "0.1";
/// what the GPU runs at in handheld mode, one of the system's own setups each. The CPU stays as it is
/// the title's plate w/ the date and the time next to the size it draws it, a lot smaller on a TV
fn clock_size(docked: bool) -> f32 {
    if docked { 0.6 } else { 0.78 }
}
const PROGRAM_ID: u64 = 0x0004_0000_0008_6300;

mod calls;
mod camera;
mod canvas;
mod given;
mod hold;
mod home;
mod input;
mod keyboard;
mod launcher;
mod making;
mod board;
mod corner;
mod overlay;
mod pace;
mod photo;
mod portrait;
mod profiles;
mod save;
mod modes;
mod words;
mod shortcuts;
mod sound;
mod town;
mod window;

extern "C" {
    static recomp_abi: u32;
    static recomp_generation: u32;
    static recomp_entry_count: u32;
    static recomp_entries: u8;
    static recomp_module_count: u32;
    static recomp_modules: u8;
    static recomp_origins: u8;
    fn nx_begin();
    fn nx_mark(what: *const std::ffi::c_char);
    fn nx_show();
    fn nx_alive() -> i32;
    fn nx_input(held: *mut u64, sticks: *mut i32, finger: *mut i32);
    fn nx_net_connect(ip: *const std::ffi::c_char, port: i32) -> i32;
    fn nx_net_send(socket: i32, bytes: *const u8, len: usize) -> i32;
    fn nx_net_recv(socket: i32, bytes: *mut u8, len: usize) -> isize;
    fn nx_net_close(socket: i32);
    fn nx_amiibo(wanted: i32, out: *mut u8) -> i32;
    fn nx_keyboard(guide: *const std::ffi::c_char, initial: *const std::ffi::c_char, max: u32, out: *mut std::ffi::c_char, size: usize) -> i32;
    fn nx_end();
    fn nx_again() -> i32;
    fn nx_close();
    fn nx_net_leave();
    fn nx_net_enough();
    fn nx_net_ways() -> i32;
    fn nx_append_end();
    fn nx_gl_start();
    fn nx_gl_proc(name: *const std::ffi::c_char) -> *const c_void;
    fn nx_gl_swap();
    fn nx_memory(total: *mut u64, used: *mut u64);
    fn nx_is_application() -> i32;
    fn nx_loading(on: i32);
    fn nx_reader_core();
    fn nx_stamp(out: *mut std::ffi::c_char, size: usize);
    fn nx_gpu_memory(out: *mut u32);
    fn nx_codes_open(file: *const std::ffi::c_char, forget: i32);
    fn nx_codes(out: *mut u32);
    fn nx_codes_told() -> *const std::ffi::c_char;
    fn nx_append(file: *const std::ffi::c_char, bytes: *const u8, size: usize);
    fn nx_gl_own_core() -> i32;
    fn nx_gl_one_core();
    fn nx_gl_handed(out: *mut u32);
    fn nx_waits(out: *mut u32);
    fn nx_docked() -> i32;
    fn nx_window_fit(docked: i32) -> i32;
    fn nx_window(out: *mut u32);
    fn nx_speed(which: u32) -> u32;
    fn nx_speed_end();
    fn nx_speeds(out: *mut u32);
    static nx_gpu_scale: std::sync::atomic::AtomicU32;
}

/// the setup the system says is in use, and the speeds it says it runs at
fn speeds() -> [u32; 4] {
    let mut n = [0u32; 4];
    // SAFETY: four numbers
    unsafe { nx_speeds(n.as_mut_ptr()) }
    n
}

fn speeds_line(n: [u32; 4]) -> String {
    format!("velocidades: modo {:#010x}, placa {} MHz, processador {} MHz, memoria {} MHz", n[0], n[1], n[2], n[3])
}

/// what really goes to the screen
fn window_size() -> [u32; 2] {
    let mut size = [0u32; 2];
    // SAFETY: two numbers
    unsafe { nx_window(size.as_mut_ptr()) }
    size
}

/// the handheld setup w/ that speed. Never asked for on the dock
fn speed(which: usize) -> String {
    // SAFETY: a plain call
    match unsafe { nx_speed(which as u32) } {
        0 => format!("placa a {} MHz no portatil", modes::MODES[which].mhz),
        error => format!("placa a {} MHz no portatil: o sistema recusou ({error:#x})", modes::MODES[which].mhz),
    }
}

/// how long the GPU's clock says a while took, next to the console's: its nanoseconds aren't the same.
/// SAFETY: the context is current here and the driver has no thread of its own yet
unsafe fn gpu_clock(gl: &glow::Context) -> Option<f64> {
    use glow::HasContext;
    let query = gl.create_query().ok()?;
    gl.finish();
    let start = Instant::now();
    gl.begin_query(glow::TIME_ELAPSED, query);
    gl.flush();
    std::thread::sleep(Duration::from_millis(40));
    let took = start.elapsed();
    gl.end_query(glow::TIME_ELAPSED);
    gl.flush();
    let told = gl.get_query_parameter_u32(query, glow::QUERY_RESULT);
    gl.delete_query(query);
    let times = took.as_nanos() as f64 / f64::from(told);
    // anything else isn't a clock's
    (told > 0 && (0.5..3.0).contains(&times)).then_some(times)
}

/// how the kept GPU code is doing
fn codes_line() -> String {
    let mut n = [0u32; 6];
    // SAFETY: six numbers
    unsafe { nx_codes(n.as_mut_ptr()) }
    // SAFETY: its own text, always ended
    let told = unsafe { std::ffi::CStr::from_ptr(nx_codes_told()) }.to_string_lossy();
    format!("codigo da placa: {} guardados, {} prontos, {} compilados, {} divergentes, {} variaram, {:.1}s no compilador{}", n[0], n[1], n[2], n[3], n[5], n[4] as f64 / 1000.0, if told.is_empty() { String::new() } else { format!(" | {told}") })
}

/// writes a line to the screen and to the log on the card
/// a line for the log. While the game runs another thread writes it: the card has whoever opens a file wait for as long
/// as the title's own files are being read, 9 s once
fn say(line: &str) {
    match RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
        true => later(&[line.to_owned()]),
        false => say_now(line),
    }
}

fn say_now(line: &str) {
    // the card first: it is what is left when the screen part fails
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{DIR}/log.txt")) {
        let _ = writeln!(f, "{line}");
    }
    println!("{line}");
    unsafe { nx_show() }
}

/// the megabytes of a file the title asks for up to its village, in that order as seen on the computer
fn first_pieces(name: &str) -> Vec<usize> {
    let mine = |line: &str| line.strip_prefix(name).and_then(|piece| piece.trim().parse().ok());
    include_str!("pieces.txt").lines().filter_map(mine).collect()
}

/// the same w/o waiting for the card, for while the game runs
fn later(lines: &[String]) {
    let file = std::ffi::CString::new(format!("{DIR}/log.txt")).unwrap();
    let text = lines.join("\n") + "\n";
    // SAFETY: a string and bytes of our own
    unsafe { nx_append(file.as_ptr(), text.as_ptr(), text.len()) }
}

/// the title's layouts as the port wants them go to the card the first time, a folder that's there already stays as it is
fn own_mods() -> std::io::Result<()> {
    let (place, mut left) = (format!("{DIR}/mods/{PROGRAM_ID:016X}"), given::mods());
    if left.is_empty() || std::path::Path::new(&place).exists() {
        return Ok(());
    }
    let making = format!("{DIR}/mods/novos");
    let _ = std::fs::remove_dir_all(&making);
    let mut count = 0;
    while let Some((&size, rest)) = left.split_first() {
        let (name, rest) = rest.split_at(size as usize);
        let (size, rest) = rest.split_at(4);
        let (file, rest) = rest.split_at(u32::from_le_bytes(size.try_into().unwrap()) as usize);
        let to = format!("{making}/romfs/{}", String::from_utf8_lossy(name));
        std::fs::create_dir_all(to.rsplit_once('/').unwrap().0)?;
        std::fs::write(to, file)?;
        (left, count) = (rest, count + 1);
    }
    // all of them or none, for a card taken out halfway
    std::fs::rename(&making, &place)?;
    say(&format!("mods criados: {count} arquivos"));
    Ok(())
}

/// set once the game runs: the log no longer holds it up
static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct Logger;
impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
            let line = format!("[{} {:.1}s] {}", r.level(), START.get_or_init(Instant::now).elapsed().as_secs_f32(), r.args());
            match RUNNING.load(std::sync::atomic::Ordering::Relaxed) && r.level() > log::Level::Error {
                true => later(&[line]),
                false => say_now(&line),
            }
        }
    }
    fn flush(&self) {}
}

/// the system's keyboard for the one the title waits on, the last button confirms
fn keyboard(system: &mut zakuro_core::System) {
    let Some(request) = system.keyboard_request().cloned() else { return };
    let text = |s: &str| std::ffi::CString::new(s.replace('\0', "")).unwrap_or_default();
    let (guide, initial) = (text(&request.hint), text(&request.text));
    let mut out = [0u8; 256];
    // SAFETY: nul terminated strings and a buffer of the size given
    let confirmed = unsafe { nx_keyboard(guide.as_ptr(), initial.as_ptr(), request.max_length as u32, out.as_mut_ptr().cast(), out.len()) } != 0;
    let typed = std::ffi::CStr::from_bytes_until_nul(&out).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    say(&format!("teclado: {}", if confirmed { "confirmado" } else { "cancelado" }));
    let button = if confirmed { request.buttons.len().saturating_sub(1) } else { 0 };
    system.answer_keyboard(&typed, button);
}

/// the system's keyboard for what goes into the title's own one, none when cancelled
fn type_in(before: &str) -> Option<String> {
    let before = std::ffi::CString::new(before).unwrap_or_default();
    let mut out = [0u8; 512];
    // SAFETY: nul terminated strings and a buffer of the size given
    let confirmed = unsafe { nx_keyboard(c"Texto para o jogo".as_ptr(), before.as_ptr(), 128, out.as_mut_ptr().cast(), out.len()) } != 0;
    say(&format!("teclado do jogo: {}", if confirmed { "digitando" } else { "cancelado" }));
    let typed = std::ffi::CStr::from_bytes_until_nul(&out).ok()?;
    confirmed.then(|| typed.to_string_lossy().into_owned())
}

/// the connection to a room on a computer
struct Net(i32);

impl Transport for Net {
    fn send(&mut self, bytes: &[u8]) -> bool {
        // SAFETY: the bytes are that long
        unsafe { nx_net_send(self.0, bytes.as_ptr(), bytes.len()) != 0 }
    }

    fn receive(&mut self, into: &mut Vec<u8>) -> bool {
        let mut part = [0u8; 4096];
        loop {
            // SAFETY: the buffer is that long
            match unsafe { nx_net_recv(self.0, part.as_mut_ptr(), part.len()) } {
                0 => return true,
                n if n > 0 => into.extend_from_slice(&part[..n as usize]),
                _ => return false,
            }
        }
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        // SAFETY: a socket of ours
        unsafe { nx_net_close(self.0) }
    }
}

/// work on the side: every thread is waited for on the way out, one that goes on when the program's memory is taken back
/// brings the console down
static ASIDE: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

fn aside(stack: usize, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    let thread = std::thread::Builder::new().stack_size(stack).spawn(work)?;
    let mut all = ASIDE.lock().unwrap_or_else(|held| held.into_inner());
    // the ones that are done
    let (done, going) = std::mem::take(&mut *all).into_iter().partition(|thread| thread.is_finished());
    *all = going;
    all.push(thread);
    drop(all);
    let done: Vec<std::thread::JoinHandle<()>> = done;
    done.into_iter().for_each(|thread| drop(thread.join()));
    Ok(())
}

/// made first on the game's thread, so it goes last: all threads done and all that was opened closed
struct Closing;

impl Drop for Closing {
    fn drop(&mut self) {
        // SAFETY: a plain call
        unsafe { nx_net_enough() }
        zakuro_fs::image::finish();
        let all = std::mem::take(&mut *ASIDE.lock().unwrap_or_else(|held| held.into_inner()));
        all.into_iter().for_each(|thread| drop(thread.join()));
        // SAFETY: on the thread that has the context, nothing draws or uses the network any more
        unsafe {
            nx_gl_one_core();
            nx_append_end();
            nx_close();
        }
    }
}

/// the room sala.txt on the card names: the computer's address (`192.168.0.10` or w/ `:port`), a password on a second line
/// none w/o the file, and w/o it local wireless stays off
fn room() -> Option<Result<Polled<Net>, String>> {
    let file = std::fs::read_to_string(format!("{DIR}/sala.txt")).ok()?;
    let mut lines = file.lines().map(str::trim);
    let address = lines.next()?;
    let password = lines.next().unwrap_or("");
    let (ip, port) = address.split_once(':').unwrap_or((address, ""));
    let port = port.parse().unwrap_or(zakuro_core::room::DEFAULT_PORT);
    let target = std::ffi::CString::new(ip).ok()?;
    // SAFETY: a nul terminated string
    let (asked, socket) = (Instant::now(), unsafe { nx_net_connect(target.as_ptr(), port as i32) });
    if socket < 0 {
        return Some(Err(format!("nao consegui conectar em {ip}:{port} (erro {}, {:.1?}, modos {})", -socket, asked.elapsed(), unsafe { nx_net_ways() })));
    }
    Some(Polled::join(Net(socket), "Switch", password, || std::thread::sleep(Duration::from_millis(10))).map_err(|error| error.to_string()))
}

/// the host's reader onto the title's
fn amiibo(system: &mut zakuro_core::System) {
    let wanted = system.nfc_wanted();
    let mut raw = [0u8; 24];
    // SAFETY: nx_amiibo fills 24 bytes
    let present = unsafe { nx_amiibo(wanted as i32, raw.as_mut_ptr()) } != 0;
    system.set_amiibo(present.then(|| Amiibo {
        uid: raw[0..7].try_into().unwrap(),
        model: raw[7..14].try_into().unwrap(),
        write_year: u16::from_le_bytes([raw[14], raw[15]]),
        write_month: raw[16],
        write_day: raw[17],
        writes: u16::from_le_bytes([raw[18], raw[19]]),
        version: raw[20],
        area_size: u16::from_le_bytes([raw[22], raw[23]]),
    }));
}

/// the top screen's picture into the photos' folder, on another core
fn photograph(pixels: Vec<u8>, (wide, tall): (u32, u32)) {
    let done = aside(512 << 10, move || {
        let mut name = [0u8; 32];
        // SAFETY: moves this thread alone; the buffer's size goes along
        unsafe {
            nx_reader_core();
            nx_stamp(name.as_mut_ptr().cast(), name.len());
        }
        let name = std::ffi::CStr::from_bytes_until_nul(&name).ok().and_then(|name| name.to_str().ok()).unwrap_or("foto").to_owned();
        let folder = format!("{DIR}/images");
        let _ = std::fs::create_dir_all(&folder);
        // two within a second
        let file = (1..100).map(|n| if n == 1 { format!("{folder}/{name}.png") } else { format!("{folder}/{name}_{n}.png") }).find(|file| !std::path::Path::new(file).exists());
        let Some(file) = file else { return };
        let kept = photo::png(&pixels, wide, tall).map_err(|error| error.to_string()).and_then(|bytes| std::fs::write(&file, bytes).map_err(|error| error.to_string()));
        later(&[match kept {
            Ok(()) => format!("foto: {file}"),
            Err(error) => format!("ERRO ao gravar a foto {file}: {error}"),
        }]);
    });
    if let Err(error) = done {
        later(&[format!("ERRO ao gravar a foto: {error}")]);
    }
}

/// both screens, one above the other, as an image file on the card
fn snapshot(frame: u32, top: &[u8], bottom: &[u8]) {
    let mut out = b"P6\n400 480\n255\n".to_vec();
    out.extend(top.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
    for row in bottom.chunks_exact(320 * 4) {
        out.extend([0u8; 40 * 3]);
        out.extend(row.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
        out.extend([0u8; 40 * 3]);
    }
    let _ = std::fs::write(format!("{DIR}/tela_{frame:04}.ppm"), out);
}

fn memory(when: &str) {
    let (mut total, mut used) = (0u64, 0u64);
    unsafe { nx_memory(&mut total, &mut used) }
    say(&format!("memoria {when}: {used} de {total} MiB em uso"));
}

/// the whole game as it is now onto the card, the one from b4 stays beside it
fn keep(system: &mut zakuro_core::System, frame: u32) {
    let start = Instant::now();
    match system.save_state() {
        Ok(state) => {
            later(&[format!("estado guardado no quadro {frame}: {} MiB em {:.1?}", state.len() >> 20, start.elapsed())]);
            // (the card is slow, the game goes on meanwhile)
            let made = aside(256 << 10, move || {
                let [new, now, old] = ["estado.novo", "estado.bin", "estado_anterior.bin"].map(|name| home::folder().join(name));
                if let Err(error) = std::fs::write(&new, state) {
                    return later(&[format!("ERRO ao gravar o estado: {error}")]);
                }
                let _ = std::fs::remove_file(&old);
                let _ = std::fs::rename(&now, &old);
                if let Err(error) = std::fs::rename(&new, &now) {
                    later(&[format!("ERRO ao gravar o estado: {error}")]);
                }
            });
            if let Err(error) = made {
                later(&[format!("ERRO ao gravar o estado: {error}")]);
            }
        }
        Err(error) => later(&[format!("ERRO ao guardar o estado: {error}")]),
    }
}

/// back to the state kept last, whether it did
fn back(system: &mut zakuro_core::System, frame: u32) -> bool {
    let start = Instant::now();
    let done = std::fs::read(home::folder().join("estado.bin")).map_err(|error| error.to_string()).and_then(|state| system.load_state(&state));
    later(&[match &done {
        Ok(()) => format!("de volta ao estado guardado, no quadro {frame}, em {:.1?}", start.elapsed()),
        Err(error) => format!("ERRO ao voltar ao estado: {error}"),
    }]);
    done.is_ok()
}

/// the files the test needs, with their sizes, and the memory there is for them
fn check() -> bool {
    if unsafe { nx_is_application() } == 0 {
        say("ABERTO PELO ALBUM: feche e abra segurando R ao iniciar um jogo.");
        return false;
    }
    memory("no inicio");
    let mut all = true;
    for name in ["game.cci", "update.cia"] {
        match std::fs::metadata(format!("{DIR}/{name}")) {
            Ok(m) => say(&format!("{name}: {} MiB", m.len() >> 20)),
            Err(error) => {
                say(&format!("FALTA {DIR}/{name}: {error}"));
                all = false;
            }
        }
    }
    all
}

fn run() {
    unsafe { nx_mark(c"8 dentro da thread".as_ptr()) }
    let _closing = Closing;
    if !check() {
        return;
    }
    // SAFETY: the tables 3dsrecomp wrote beside the code linked in
    let code = unsafe {
        Linked::new(
            PROGRAM_ID,
            recomp_abi,
            addr_of!(recomp_entries) as *const c_void,
            recomp_entry_count,
            addr_of!(recomp_modules) as *const c_void,
            recomp_module_count,
        )
        .with_origins(recomp_generation, addr_of!(recomp_origins) as *const c_void)
    };
    let Some(mut menu) = home::Home::choose(code) else { return };
    let config = Config {
        linked: Some(code),
        update: Some(format!("{DIR}/update.cia").into()),
        data_dir: Some(DIR.into()),
        ..Config::default()
    };
    say(&format!("FallenLeaf v{VERSION}, carregando o jogo..."));
    let opened = Instant::now();
    // the official fast clock, till the first frame
    // SAFETY: plain calls
    unsafe { nx_loading(1) }
    zakuro_fs::image::HOLD.store(true, std::sync::atomic::Ordering::Release);
    if let Err(error) = own_mods() {
        say(&format!("mods: {error}"));
    }
    let _ = zakuro_fs::image::READER_STARTS.set(|| unsafe { nx_reader_core() });
    let _ = zakuro_fs::image::FIRST.set(first_pieces);
    // the computer may be off, nothing waits for its answer
    let (told, joining) = std::sync::mpsc::channel();
    let _ = aside(256 << 10, move || {
        if let Some(joined) = room() {
            let _ = told.send(joined);
        }
    });
    let start = Instant::now();
    let mut system = match zakuro_core::loader::load(format!("{DIR}/game.cci"), config) {
        Ok(system) => system,
        Err(error) => {
            say(&format!("ERRO ao carregar: {error}"));
            return menu.trouble(&words::tf("O jogo não carregou: {0}", &[&error]));
        }
    };
    system.services.fs.user_dir = home::folder().join("user");
    say(&format!("save em {}", system.services.fs.user_dir.display()));
    drop(menu);
    say(&format!("carregado em {:.1?}", start.elapsed()));
    memory("depois de carregar");

    say("mostrando as telas. SEGURE + e - juntos para voltar ao menu, analogico direito liga e desliga o mapa.");
    // vertices go to the GPU, this file on the card keeps them on the CPU like b4
    if std::path::Path::new(&format!("{DIR}/cpu_vertices.txt")).exists() {
        std::env::set_var("ACNL_CPU_VERTICES", "1");
        say("vertices no processador (cpu_vertices.txt)");
    }
    if std::path::Path::new(&format!("{DIR}/trace.txt")).exists() {
        std::env::set_var("ACNL_TRACE", "1");
    }
    // this file on the card keeps a buffer apiece per draw, like b4, to compare
    if std::path::Path::new(&format!("{DIR}/old_buffers.txt")).exists() {
        std::env::set_var("ACNL_OLD_BUFFERS", "1");
        say("um buffer por desenho (old_buffers.txt)");
    }
    // the GPU's own code of every shader so far, not when the last run died on its first screens
    let codes = std::ffi::CString::new(format!("{DIR}/shaders.gpu")).unwrap();
    let forget = std::path::Path::new(&format!("{DIR}/shaders.busy")).exists();
    // SAFETY: b4 the driver compiles anything, a string of our own
    unsafe { nx_codes_open(codes.as_ptr(), forget as i32) }
    unsafe { nx_gl_start() }
    // SAFETY: the context was just made current here
    match unsafe { gpu_clock(&glow::Context::from_loader_function_cstr(|name| nx_gl_proc(name.as_ptr()))) } {
        Some(times) => {
            say(&format!("relogio da placa: 1 ns dela sao {times:.3} do console"));
            // SAFETY: an atomic
            unsafe { nx_gpu_scale.store((times * 1000.0) as u32, std::sync::atomic::Ordering::Relaxed) }
        }
        None => say("relogio da placa: nao deu para comparar, os tempos dela ficam como ela diz"),
    }
    // the driver's work on another core, unless that didn't get past the first screens last time, or this file says not to
    let (alone, trying) = (format!("{DIR}/um_nucleo.txt"), format!("{DIR}/nucleo.busy"));
    let failed = std::fs::remove_file(&trying).is_ok();
    if failed || std::path::Path::new(&alone).exists() {
        say(if failed { "driver de video no nucleo do jogo: a abertura anterior nao chegou ao fim" } else { "driver de video no nucleo do jogo (um_nucleo.txt)" });
    } else {
        let _ = std::fs::write(&trying, b"");
        // SAFETY: the context was just made current here
        let own = unsafe { nx_gl_own_core() } != 0;
        say(if own { "driver de video em um nucleo so dele" } else { "driver de video no nucleo do jogo: este driver nao deixa" });
    }
    match system.gpu.enable_gl_renderer(&mut |name| unsafe { nx_gl_proc(name.as_ptr()) }) {
        Ok(name) => say(&format!("desenhando com {name}")),
        Err(error) => return say(&format!("ERRO no OpenGL: {error}")),
    }
    // SAFETY: the context nx_gl_start made current on this thread
    let window = window::Window::new(unsafe { glow::Context::from_loader_function_cstr(|name| nx_gl_proc(name.as_ptr())) });
    let mut member = None::<Polled<Net>>;
    let mut friends = 0;
    // the list of setups was another kind b4 v38: it starts over from the ones seen on the PC, not from none
    let (setups, seed) = (format!("{DIR}/shaders.bin"), include_bytes!("setups.bin"));
    let had = std::fs::read(&setups).unwrap_or_default();
    if !had.starts_with(&seed[..8]) {
        say(&format!("cache shaders.bin {} para o formato novo: {} combinacoes de partida, a primeira abertura demora mais", if had.is_empty() { "criado" } else { "trocado" }, (seed.len() - 8) / 144));
        let _ = std::fs::write(&setups, seed);
    }
    say(&system.gpu.set_gl_shader_cache(setups.into()));
    say(&codes_line());
    // each step up to the first frame timed: 7 to 15 s went by there on the console and no line said where
    let mut steps = vec![("efeitos", opened.elapsed())];
    // SAFETY: a plain call
    unsafe { nx_loading(0) }
    steps.push(("relogio", opened.elapsed()));
    say(&format!("pronto para o primeiro quadro em {:.1?}", opened.elapsed()));
    steps.push(("registro", opened.elapsed()));
    let mut sound = match sound::Sound::open(zakuro_core::AUDIO_SAMPLE_RATE) {
        Ok(sound) => Some(sound),
        Err(error) => {
            say(&format!("SEM SOM: {error}"));
            None
        }
    };
    steps.push(("som", opened.elapsed()));
    let run = Instant::now();
    let (mut block, mut counted, mut ran) = (Instant::now(), 0u32, 0u32);
    let (mut emulating, mut showing) = (0.0, 0.0);
    // SAFETY: a plain call
    let mut docked = unsafe { nx_docked() } != 0;
    say(if docked { "console na base" } else { "console em modo portatil" });
    let mut right_stick = corner::Stick::default();
    let mut pictured = false;
    let mut latch = input::Latch::default();
    // the small screen goes away while it has nothing to show
    let (mut empty, mut looking) = (false, 0.0);
    let mut found = None::<overlay::Found>;
    // where the walking map is on the bottom screen, shown alone
    let mut chart = None::<[i32; 4]>;
    // with the menu's tabs around it the player walks, else someone shows it
    let mut walking = false;
    let mut photo = photo::Photo::default();
    // frames since the window last changed
    let mut stood = 0u32;
    // a dialog's empty screen, where answers may come up any moment
    let mut dialog = true;
    // the bottom screen as last seen, where the title had it when the look began, and the frames since
    let (mut latest, mut looked, mut since, mut flying) = (Vec::<u8>::new(), 0u32, 0u32, false);
    // what the window shows: the top screen's buffer, the layout and the overlay's look, and the frames w/o a new picture
    let (mut standing, mut still, mut skipped) = (None, 0u32, 0u32);
    let mut looks = 0u32;
    // for the log: how often A went down, and how often the title got to see it
    let (mut asked, mut given, mut gave) = (0u32, 0u32, false);
    // on the map screen: the button picked (Here to begin w/), the frames its tap has left and what was held b4
    let (mut pick, mut tapping, mut last) = (1usize, 0u32, 0u64);
    // same on the clock's screens and the pockets
    let mut swallowed = 0u64;
    let (mut picker, mut targets, mut cut_out) = (board::Picker::default(), Vec::<board::Target>::new(), Vec::<u8>::new());
    let mut corner = corner::Corner::default();
    let mut shortcuts = shortcuts::Shortcuts::default();
    let mut typing = keyboard::Keyboard::default();
    let (mut before, mut leaving) = (0u64, None::<Instant>);
    let mut pace = pace::Pace::new(Instant::now());
    // how it's drawn, on the dock and off it
    let mut modes = modes::Modes::read(DIR);
    let sized = |modes: &modes::Modes, docked: bool| modes.scale(docked);
    // said on the screen for a while when it changes: the picture's maker, till when, and which one it is
    let mut plates = home::font().and_then(|font| canvas::Canvas::new(font).map_err(|error| say(&format!("sem avisos na tela: {error}"))).ok());
    let (mut told, mut telling) = (None::<Instant>, 0u32);
    // whether any of that changed since the last lines in the log
    let mut mixed = false;
    // something's to be said w/ this picture
    let mut saying = false;
    // which camera is on outdoors, as the last run left it
    let camera_file = format!("{DIR}/camera.txt");
    let mut camera = camera::Camera::new(camera::View::named(std::fs::read_to_string(&camera_file).unwrap_or_default().trim()));
    let mut hold = hold::Hold::default();
    system.gpu.gl_clock(clock_size(docked));
    system.gpu.gl_scale(sized(&modes, docked));
    // SAFETY: on the thread that has the context
    let mut tall = unsafe { nx_window_fit(docked as i32) };
    window.tall.set(tall);
    // the GPU's speed in handheld mode, the fast one until the player says otherwise
    let kept_file = format!("{DIR}/{}", modes::FILE);
    let _ = std::fs::write(&kept_file, modes.text());
    say(&speeds_line(speeds()));
    if docked {
        say("placa na velocidade do sistema para a base");
    } else {
        say(&speed(modes.handheld));
        say(&speeds_line(speeds()));
    }
    let size = window_size();
    say(&format!("janela {}x{}, escala {}x, perfil do portatil {}, base em {}x", size[0], size[1], sized(&modes, docked), modes.mode().key, modes.dock));
    steps.push(("ajustes", opened.elapsed()));
    // only now, w/ all of our own files done: from here on the title's are read, and the card is slow for anyone else
    RUNNING.store(true, std::sync::atomic::Ordering::Relaxed);
    zakuro_fs::image::HOLD.store(false, std::sync::atomic::Ordering::Release);
    for frame in 1u32.. {
        let started = Instant::now();
        if frame == 2 {
            steps.push(("primeiro quadro", opened.elapsed()));
            say(&format!("passos da abertura: {}", steps.iter().map(|(name, at)| format!("{name} ate {:.2}s", at.as_secs_f64())).collect::<Vec<_>>().join(", ")));
        }
        if unsafe { nx_alive() } == 0 {
            break;
        }
        let (mut held, mut sticks, mut finger) = (0u64, [0i32; 4], [0i32; 2]);
        // SAFETY: the arrays are the sizes nx_input fills
        unsafe { nx_input(&mut held, sticks.as_mut_ptr(), finger.as_mut_ptr()) }
        if right_stick.step(held & input::nx::STICK_R != 0, held & input::nx::STICK_L != 0, started) {
            corner.force();
        }
        let layout = right_stick.view as u32;
        if told.is_some_and(|till| started >= till) {
            window.tell(None);
            (told, telling) = (None, telling + 1);
        }
        // the left stick pressed in and a direction: the next of the three ways in handheld mode, 3 or 4 times the size on the dock
        if held & input::nx::STICK_L != 0 {
            let down = held & !before;
            let (more, less) = (down & (input::nx::UP | input::nx::RIGHT) != 0, down & (input::nx::DOWN | input::nx::LEFT) != 0);
            let turned = more != less && modes.turn(docked, more);
            if more != less {
                // said at either end too, where nothing changes
                saying = true;
            }
            if turned {
                mixed = true;
                system.gpu.gl_scale(sized(&modes, docked));
                later(&[if docked { format!("base em {}x, no quadro {frame}", modes.dock) } else { format!("perfil {} em {}x, {}, no quadro {frame}", modes.mode().key, modes.mode().scale, speed(modes.handheld)) }]);
                let (file, kept) = (kept_file.clone(), modes.text());
                let _ = aside(64 << 10, move || drop(std::fs::write(file, kept)));
            }
            // w/ L the game is kept as it is, w/ R it goes back to that
            let pressed = held & !before;
            if pressed & input::nx::L != 0 {
                keep(&mut system, frame);
                pace = pace::Pace::new(Instant::now());
            } else if pressed & input::nx::R != 0 && back(&mut system, frame) {
                (typing, shortcuts, picker, latch) = Default::default();
                (found, chart, empty, dialog, standing) = (None, None, false, true, None);
                latest.clear();
                corner.turn();
                pace = pace::Pace::new(Instant::now());
            }
            swallowed |= held & (input::nx::UP | input::nx::DOWN | input::nx::LEFT | input::nx::RIGHT | input::nx::L | input::nx::R);
        }
        asked += (held & !before & input::nx::A != 0) as u32;
        let pressed = held & !before & (input::nx::A | input::nx::B | input::nx::X | input::nx::Y) != 0;
        before = held;
        // both for a second, so neither alone ever leaves
        let both = input::nx::PLUS | input::nx::MINUS;
        leaving = (held & both == both).then(|| leaving.unwrap_or(started));
        if leaving.is_some_and(|since| since.elapsed() >= Duration::from_secs(1)) {
            // SAFETY: a plain call
            say(if unsafe { nx_again() } != 0 { "de volta ao menu" } else { "saindo: este carregador nao abre o menu de novo" });
            break;
        }
        // L, R, ZL and ZR on a menu that only has icons for something tap them
        // the title's own keyboard brings up the system's, what's typed there is tapped in
        if found.is_some_and(|found| found.map) {
            let way = |held: u64, sticks: i32| match () {
                _ if held & input::nx::LEFT != 0 || sticks < -16000 => 1u64 << 40,
                _ if held & input::nx::RIGHT != 0 || sticks > 16000 => 1 << 41,
                _ => 0,
            };
            let now = (held & input::nx::A) | way(held, sticks[0]);
            let pressed = now & !last;
            last = now;
            if pressed & (1 << 40) != 0 {
                pick = 0;
            }
            if pressed & (1 << 41) != 0 {
                pick = 1;
            }
            if pressed & input::nx::A != 0 {
                tapping = 8;
            }
            // none of these reach the title here
            swallowed |= held & (input::nx::A | input::nx::LEFT | input::nx::RIGHT | input::nx::UP | input::nx::DOWN);
            sticks[..2].fill(0);
        } else {
            (pick, tapping, last) = (1, 0, held & input::nx::A);
        }
        let board_tap = match found.and_then(|found| found.board) {
            // a menu of the title's over it takes the buttons itself
            Some(shown) if targets.is_empty() => {
                picker.step(shown, &targets, std::array::from_fn(|i| held & [input::nx::LEFT, input::nx::RIGHT, input::nx::UP, input::nx::DOWN, input::nx::A, input::nx::B][i] != 0));
                None
            }
            Some(shown) => {
                use input::nx::*;
                let tap = picker.step(shown, &targets, [
                    held & LEFT != 0 || sticks[0] < -16000,
                    held & RIGHT != 0 || sticks[0] > 16000,
                    held & UP != 0 || sticks[1] > 16000,
                    held & DOWN != 0 || sticks[1] < -16000,
                    held & A != 0,
                    held & B != 0,
                ]);
                let clock = shown.clock();
                swallowed |= held & (A | LEFT | RIGHT | UP | DOWN | if clock { B } else { 0 });
                sticks[..2].fill(0);
                tap
            }
            None => {
                picker.leave();
                None
            }
        };
        // a press that did something here isn't another one for what comes up next
        swallowed &= held;
        held &= !swallowed;
        let typing_now = typing.hidden();
        // Up held outdoors: the other camera. A short one goes to the title once it's let go
        match camera.up(held & input::nx::UP != 0, walking && !typing_now && found.is_none() && held & input::nx::STICK_L == 0) {
            camera::Up::Through => {}
            camera::Up::Kept => held &= !input::nx::UP,
            camera::Up::Late => held |= input::nx::UP,
            camera::Up::Turn => {
                held &= !input::nx::UP;
                mixed = true;
                let name = camera.view.name();
                let (file, name) = (camera_file.clone(), name.to_owned());
                later(&[format!("camera {name} no quadro {frame}")]);
                let _ = aside(64 << 10, move || drop(std::fs::write(file, name)));
            }
        }
        {
            let memory = std::cell::RefCell::new(&mut system.memory);
            camera.step(|at, out| memory.borrow_mut().read_bytes(at, out), |at, line| memory.borrow_mut().write_bytes(at, line));
        }
        let (flat, away) = camera.flat();
        system.gpu.gl_flatten(flat, away);
        // what its field holds
        let field = keyboard::read(|at, out| system.memory.read_bytes(at, out));
        let ours = typing.step(held, &field, || if typing_now || latest.is_empty() { system.read_screen(Screen::Bottom) } else { latest.clone() }, type_in);
        system.hush(typing.quiet());
        if let Some((at, text)) = typing.take_write() {
            system.memory.write_bytes(at, &text);
        }
        let (held, tapped) = match ours {
            keyboard::Input::Back => (input::nx::B, None),
            keyboard::Input::Player => shortcuts.step(held, || system.read_screen(Screen::Bottom)),
            keyboard::Input::Ours(tap) => (0, tap),
        };
        if ours != keyboard::Input::Player {
            (finger, sticks) = ([-1; 2], [0; 4]);
        }
        // the title takes its photo on both, this is the same moment
        const BOTH: u64 = input::nx::L | input::nx::R;
        match photo.step(held & BOTH == BOTH) {
            photo::Do::Nothing => {}
            photo::Do::Big => system.gpu.gl_scale(modes::Modes::most(docked)),
            photo::Do::Take => {
                system.gpu.gl_scale(sized(&modes, docked));
                let size = (tall as u32 * 16 / 9, tall as u32);
                let picture = system.screen_buffer(Screen::Top).and_then(|(addr, stride)| system.gpu.gl_presented_as(addr, stride, 400, size.0, size.1));
                match picture {
                    Some(picture) => photograph(picture, size),
                    None => later(&["a foto ficou sem imagem".to_owned()]),
                }
                standing = None;
            }
        }
        given += (held & input::nx::A != 0 && !gave) as u32;
        gave = held & input::nx::A != 0;
        let finger = (finger[0] >= 0).then_some((finger[0], finger[1]));
        // each new picture of the bottom screen is copied out behind the GPU's back and looked at once it's here
        let at = Instant::now();
        let mut seen = system.gpu.gl_glimpsed(320, 240);
        flying &= seen.is_none();
        since += 1;
        if let Some((addr, stride)) = system.screen_buffer(Screen::Bottom) {
            // one at a time, a picture that comes meanwhile is still new after it
            // w/ nothing to cut out of it or type into it, it only goes in the corner: a look now and then does
            let every = if found.is_some() || dialog || typing_now { 1 } else if corner.shown() { 3 } else { 6 };
            if !flying && since >= every && (addr != looked || since >= 8) {
                // it can't when the GPU doesn't have that screen, the CPU made it
                if system.gpu.gl_glimpse(addr, stride, 320, 240) {
                    (looked, since, flying) = (addr, 0, true);
                } else if since >= 4 {
                    seen = Some(system.read_screen(Screen::Bottom));
                    since = 0;
                }
            }
        }
        if let Some(bottom) = seen {
            let sought = if bottom != latest { overlay::find(&bottom) } else { None };
            let seen = if sought.is_none() && bottom != latest { overlay::chart(&bottom) } else { None };
            // a page being turned leaves the last one up
            if bottom != latest && !hold.keeps(sought.is_none() && seen.is_none()) {
                found = sought;
                // indoors there's only the icons, all of them on buttons
                empty = shortcuts::blank(&bottom) || (found.is_none() && seen.is_none() && shortcuts::menu(&bottom) == Some(shortcuts::Menu::Bare));
                if seen.is_some() != chart.is_some() {
                    corner.turn();
                }
                chart = seen;
                walking = chart.is_some() && shortcuts::menu(&bottom).is_some();
                if let Some(board) = found.and_then(|found| found.board) {
                    targets = board::targets(board, &bottom);
                    cut_out = board::cut_out(board, &bottom);
                }
                dialog = overlay::waiting(&bottom);
                latest = bottom;
                looks += 1;
            }
        }
        corner.step(empty || found.is_some() || typing.hidden(), pressed);
        looking += at.elapsed().as_secs_f64();
        let shown = if empty || typing.hidden() || found.is_some() || chart.is_some() || !corner.shown() { 1 } else { layout };
        let map = chart.filter(|_| corner.shown() && layout != 1).map(|from| overlay::Found::chart(from, match layout {
            2 => overlay::Place::Middle,
            _ if docked => overlay::Place::Least,
            _ => overlay::Place::Low,
        }));
        let over = found.or(map).filter(|_| !typing.hidden());
        // a finger on what was laid over the top screen is one on the box it came from
        let touch = input::touch(finger, shown, latch.dragging()).or_else(|| {
            let finger = finger?;
            if over?.board.is_some() {
                return board::touch(finger);
            }
            over?.cuts.iter().flatten().find_map(|cut| cut.touch(finger))
        });
        let turning = hold.on() && found.is_some_and(|found| found.board.is_some());
        let tapped = tapped.or(board_tap.filter(|_| !turning));
        let tapped = match tapping {
            0 => tapped,
            _ => {
                tapping -= 1;
                Some(overlay::MAP_TAPS[pick])
            }
        };
        hold.step(tapped.or(touch), found.is_some_and(|found| found.board.is_some()), chart.is_some(), held & (input::nx::B | input::nx::X) != 0);
        let (circle_x, circle_y) = input::stick(sticks[0], sticks[1]);
        // the free camera has the right stick, the title's own C-stick does next to nothing outdoors
        let turn = input::stick(sticks[2], sticks[3]);
        let free = camera.view == camera::View::Free && walking;
        if free {
            camera.look(turn);
        }
        let (c_stick_x, c_stick_y) = if free { (0.0, 0.0) } else { turn };
        system.set_input(InputState {
            buttons: PadState::from_bits_truncate(latch.buttons(input::buttons(held))),
            circle_x,
            circle_y,
            c_stick_x,
            c_stick_y,
            touch: tapped.or(latch.touch(touch)),
            tilt: [0.0; 2],
        });
        keyboard(&mut system);
        amiibo(&mut system);
        if let Ok(joined) = joining.try_recv() {
            match joined {
                Ok(mut joined) => {
                    joined.playing("Animal Crossing: New Leaf");
                    say(&format!("sala: entrei em {}", joined.room()));
                    system.room = Some(joined.link());
                    member = Some(joined);
                }
                Err(error) => say(&format!("sala: {error}")),
            }
        }
        if let Some(room) = &mut member {
            if !room.pump() {
                say("sala: a conexao caiu");
                member = None;
            } else if room.members().len() != friends {
                friends = room.members().len();
                say(&format!("sala: {friends} na sala"));
            }
        }
        let at = Instant::now();
        let outcome = system.run_frame();
        let made = system.take_audio();
        if let Some(sound) = &mut sound {
            sound.push(&made);
        }
        // what the title sent goes out right away
        if let Some(room) = &mut member {
            room.pump();
        }
        emulating += at.elapsed().as_secs_f64();
        let at = Instant::now();
        counted += 1;
        if std::mem::take(&mut saying) {
            if let Some(plates) = &mut plates {
                plates.fit(tall);
                let (pixels, wide, high) = plates.plate(&modes.told(docked, tall));
                window.tell(Some((&pixels, wide, high)));
                (told, telling) = (Some(Instant::now() + Duration::from_secs(2)), telling + 1);
            }
        }
        // the title draws every other frame, the ones between have nothing new to put up
        let now = (system.screen_buffer(Screen::Top), shown, over.is_some(), (pick, picker.pick, layout), looks * (over.is_some() || shown != 1) as u32, telling);
        still = if standing == Some(now) { still + 1 } else { 0 };
        // the second screen's pictures fall between the top one's: they go up together, twice as many don't fit
        stood += 1;
        let alone = still == 0 && stood < 2 && standing.is_some_and(|was| was.0 == now.0 && was.1 == now.1 && was.5 == now.5);
        if alone {
            skipped += 1;
        } else if still == 0 || still % 8 == 0 {
            stood = 0;
            let whole = over.is_some_and(|found| found.board.is_some());
            window.show(&mut system, shown, &latest, looks, over.map(|found| (found, if whole { &cut_out[..] } else { &latest[..] })), targets.get(picker.pick).copied().filter(|_| whole), pick);
            // SAFETY: a plain call
            unsafe { nx_gl_swap() }
            standing = Some(now);
        } else {
            skipped += 1;
        }
        showing += at.elapsed().as_secs_f64();
        // both sticks pressed in: a picture of the screens on the card
        let picture = held & (input::nx::STICK_L | input::nx::STICK_R) == (input::nx::STICK_L | input::nx::STICK_R);
        if picture && !std::mem::replace(&mut pictured, picture) {
            let top = system.read_screen(Screen::Top);
            let bottom = system.read_screen(Screen::Bottom);
            snapshot(frame, &top, &bottom);
        }
        pictured = picture;
        // SAFETY: a plain call
        if docked != (unsafe { nx_docked() } != 0) {
            docked = !docked;
            mixed = true;
            system.gpu.gl_clock(clock_size(docked));
            system.gpu.gl_scale(sized(&modes, docked));
            // SAFETY: on the thread that has the context
            tall = unsafe { nx_window_fit(docked as i32) };
            window.tall.set(tall);
            // (all of it is put up anew)
            standing = None;
            saying = true;
            let fast = if docked { "placa na velocidade do sistema".to_owned() } else { speed(modes.handheld) };
            let size = window_size();
            later(&[format!("console passou para {} no quadro {frame}: janela {}x{}, escala {}x, {fast}", if docked { "a base" } else { "o modo portatil" }, size[0], size[1], sized(&modes, docked))]);
        }
        let ended = outcome != FrameOutcome::Completed;
        if frame == 1 || frame == 10 || frame % 300 == 0 || ended {
            let fps = counted as f64 / block.elapsed().as_secs_f64();
            let (mut pool, mut handed) = ([0u32; 5], [0u32; 4]);
            // SAFETY: five numbers and three
            unsafe {
                nx_gpu_memory(pool.as_mut_ptr());
                nx_gl_handed(handed.as_mut_ptr());
            }
            let mut waits = [0u32; 11];
            // SAFETY: eleven numbers
            unsafe { nx_waits(waits.as_mut_ptr()) }
            let ms = |us: u32| f64::from(us) / 1e3;
            let report = system.gpu.gl_report();
            let (took, clocks, shown_size) = (system.gpu.gl_took(), speeds(), window_size());
            // sleep may have it back at the usual one
            if !docked && clocks[1] > 0 && clocks[1].abs_diff(modes.mode().mhz) > 12 {
                later(&[format!("placa a {} MHz em vez de {}: {}", clocks[1], modes.mode().mhz, speed(modes.handheld))]);
            }
            let lines = [
                format!("quadro {frame}: {outcome:?}, {fps:.1} fps, {}", system.status_line()),
                format!("tempos: emular {emulating:.2}s (inclui o gpu), mostrar {showing:.2}s"),
                report,
                format!(
                    "esperas: jogo com a fila cheia {} vezes {:.1} ms, esvaziando a fila {} vezes {:.1} ms, pela placa {} vezes {:.1} ms | video pela janela {} vezes {:.1} ms (pior {:.1}), pela placa {} vezes {:.1} ms | segunda tela do jeito antigo {} vezes, {} quadrados refeitos | console {}",
                    waits[0], ms(waits[1]), waits[2], ms(waits[3]), waits[9], ms(waits[10]), waits[4], ms(waits[5]), ms(waits[6]), waits[7], ms(waits[8]), window.waited.take(), window.honed.take(), if docked { "na base" } else { "portatil" }
                ),
                format!("olhar a segunda tela {looking:.2}s, {looks} imagens novas dela | quadros sem imagem nova {skipped}"),
                format!("A apertado {asked} vezes, {given} chegaram ao jogo | segunda tela: {:?} mapa {} vazia {empty} teclado {}", found.map(|found| (found.board, found.map)), chart.is_some(), typing.hidden()),
                format!("memoria da placa: {} MiB em uso, {} esperando, {} reaproveitados, {} novos, escritas atrasadas {}", pool[0], pool[1], pool[2], pool[3], pool[4]),
                format!(
                    "desempenho: {}, perfil {}, janela {}x{}, escala {}x, placa {} MHz medidos, imagem na placa {:.1} ms (cena {:.1} e janela {:.1}, pior cena {:.1}, limite 33.3), camera {}{}",
                    if docked { "na base" } else { "portatil" }, if docked { "da base" } else { modes.mode().key }, shown_size[0], shown_size[1], sized(&modes, docked), clocks[1], took[0] + took[1], took[0], took[1], took[2], camera.view.name(), if std::mem::take(&mut mixed) { ", MUDOU no meio deste bloco" } else { "" }
                ),
                speeds_line(clocks),
                codes_line(),
                match &sound {
                    Some(sound) => {
                        let (dry, waiting) = sound.state();
                        format!("som: {dry} falhas, {waiting} ms na fila")
                    }
                    None => "som: nenhum".to_owned(),
                },
                {
                    let [asked, asking, waited, waiting] = std::array::from_fn(|i| zakuro_fs::image::SPENT[i].swap(0, std::sync::atomic::Ordering::Relaxed));
                    format!("arquivos do jogo: {asked} pedidos em {:.2}s, {waited} pedacos esperados em {:.2}s", asking as f64 / 1e6, waiting as f64 / 1e6)
                },
                format!("outro nucleo: {} KiB de comandos nele, {} KiB feitos aqui, {} esperas, {:.2}s de trabalho ({:.1} ms de processador por quadro)", handed[0] >> 10, handed[1] >> 10, handed[2], handed[3] as f64 / 1000.0, f64::from(handed[3]) / f64::from(counted.max(1))),
            ];
            match ended {
                true => lines.iter().for_each(|line| say_now(line)),
                false => later(&lines),
            }
            if frame == 300 {
                // (not here, the card may be busy)
                let _ = aside(64 << 10, || drop(std::fs::remove_file(format!("{DIR}/nucleo.busy"))));
            }
            (skipped, asked, given) = (0, 0, 0);
            (emulating, showing, looking) = (0.0, 0.0, 0.0);
            (block, counted) = (Instant::now(), 0u32);
        }
        ran = frame;
        // while tracing, the first frames one by one
        if std::env::var_os("ACNL_TRACE").is_some() && frame <= 900 && (frame % 20 == 0 || started.elapsed().as_secs() >= 1) {
            say(&format!("trace quadro {frame}: {:.2?}", started.elapsed()));
        }
        if ended {
            break;
        }
        // never faster than the console it comes from
        std::thread::sleep(pace.wait(Instant::now()));
    }
    let secs = run.elapsed().as_secs_f64();
    RUNNING.store(false, std::sync::atomic::Ordering::Relaxed);
    drop(sound);
    // SAFETY: on the thread that has the context
    unsafe {
        nx_gl_one_core();
        nx_speed_end();
    }
    let _ = std::fs::remove_file(format!("{DIR}/nucleo.busy"));
    // left on purpose: what was loaded isn't to blame, even when it was too soon to tell
    let _ = std::fs::remove_file(format!("{DIR}/shaders.busy"));
    say(&format!("TOTAL: {ran} quadros em {secs:.1} s, media {:.1} fps", ran as f64 / secs));
    memory("no fim");
    if !system.fatal_errors.is_empty() {
        say(&format!("erros fatais: {}", system.fatal_errors.join("; ")));
    }
}

fn main() {
    unsafe { nx_mark(c"2 main do Rust".as_ptr()) }
    unsafe { nx_begin() }
    unsafe { nx_mark(c"3 console aberto".as_ptr()) }
    unsafe { nx_mark(c"4 antes de criar a pasta".as_ptr()) }
    let _ = std::fs::create_dir_all(DIR);
    unsafe { nx_mark(c"5 antes de apagar o log".as_ptr()) }
    // the last run's stays for one more, a second try would hide why the first one ended
    let _ = std::fs::remove_file(format!("{DIR}/log_anterior.txt"));
    let _ = std::fs::rename(format!("{DIR}/log.txt"), format!("{DIR}/log_anterior.txt"));
    unsafe { nx_mark(c"6 antes do logger".as_ptr()) }
    let _ = log::set_logger(&Logger);
    log::set_max_level(log::LevelFilter::Info);
    // (a panic ends the program right there)
    std::panic::set_hook(Box::new(|info| {
        say(&format!("PANIC: {info}"));
        unsafe { nx_net_leave() }
    }));
    // the recompiled code runs on this thread and needs more stack than the main one has
    unsafe { nx_mark(c"7 antes de criar a thread".as_ptr()) }
    match std::thread::Builder::new().stack_size(8 << 20).spawn(run) {
        Ok(thread) => drop(thread.join()),
        Err(error) => say(&format!("sem thread: {error}")),
    }
    unsafe { nx_end() }
}
