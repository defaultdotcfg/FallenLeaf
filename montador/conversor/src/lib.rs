//! the title's code as C and nothing more: conversor <update.cia> <dir>
use recomp3ds::build::{self, Event};
use recomp3ds::Mods;
use std::path::Path;

pub fn run() -> i32 {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [rom, dir] = words.as_slice() else {
        eprintln!("conversor <update.cia> <pasta>");
        return 2;
    };
    let told = |event: Event| match event {
        Event::Generated { files, bytes, .. } => eprintln!("gerado {files} {bytes}"),
        Event::Note(note) => eprintln!("nota {note}"),
        _ => {}
    };
    match build::generate(Path::new(rom), |_| Path::new(dir).to_owned(), None, Mods::default(), &told) {
        Ok(made) => {
            eprintln!("titulo {:016X} {}", made.title.program_id(), made.title.exheader.title);
            0
        }
        Err(why) => {
            eprintln!("erro {why}");
            1
        }
    }
}

/// what wasi's start calls, the linking being done by its own clang
#[cfg(target_os = "wasi")]
#[no_mangle]
pub extern "C" fn __main_void() -> i32 {
    run()
}

/// what the windows program is linked from by zig
#[cfg(windows)]
#[no_mangle]
pub extern "C" fn conversor_main() -> i32 {
    run()
}
