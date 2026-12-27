//! how the game is drawn and how fast the GPU goes: one of three ways in handheld mode, 3 or 4 times the size on the dock,
//! where the system's own docked speed is never touched
use crate::words::{t, tf};

pub struct Mode {
    pub name: &'static str,
    /// how the file has it
    pub key: &'static str,
    /// how many times the console's resolution
    pub scale: u32,
    /// the GPU's speed. A mode's place in the list is its setup's place in gpumem.c
    pub mhz: u32,
}

pub const MODES: [Mode; 3] = [
    Mode { name: "Econômico", key: "economico", scale: 2, mhz: 307 },
    Mode { name: "Equilibrado", key: "equilibrado", scale: 3, mhz: 384 },
    Mode { name: "Máximo", key: "maximo", scale: 3, mhz: 460 },
];
pub const FILE: &str = "desempenho.txt";
/// on the dock, the usual one last
const DOCK: [u32; 2] = [3, 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modes {
    /// which of MODES
    pub handheld: usize,
    /// the size on the dock
    pub dock: u32,
}

impl Default for Modes {
    fn default() -> Modes {
        Modes { handheld: MODES.len() - 1, dock: DOCK[1] }
    }
}

impl Modes {
    /// `kept` is the file, the others what v47 and older left: the size, and the GPU's setup
    pub fn new(kept: Option<&str>, scale: Option<u32>, speed: Option<usize>) -> Modes {
        let usual = Modes::default();
        if let Some(kept) = kept {
            let handheld = kept.split_whitespace().find_map(|word| MODES.iter().position(|mode| mode.key == word));
            let dock = kept.split_whitespace().find_map(|word| DOCK.into_iter().find(|size| word == format!("{size}x")));
            return Modes { handheld: handheld.unwrap_or(usual.handheld), dock: dock.unwrap_or(usual.dock) };
        }
        let handheld = match (scale, speed) {
            (Some(1 | 2), _) => 0,
            (_, Some(0 | 1)) => 1,
            _ => usual.handheld,
        };
        Modes { handheld, ..usual }
    }

    /// as the folder has it
    pub fn read(dir: &str) -> Modes {
        let text = |name: &str| std::fs::read_to_string(format!("{dir}/{name}")).ok();
        let number = |name: &str| text(name).and_then(|text| text.trim().parse::<u32>().ok());
        Modes::new(text(FILE).as_deref(), number("resolucao.txt"), number("placa.txt").map(|n| n as usize))
    }

    pub fn text(&self) -> String {
        format!("{}\nbase {}x\n", self.mode().key, self.dock)
    }

    pub fn mode(&self) -> &'static Mode {
        &MODES[self.handheld]
    }

    pub fn scale(&self, docked: bool) -> u32 {
        if docked { self.dock } else { self.mode().scale }
    }

    /// one more or one less of what's in use: true when there was one
    pub fn turn(&mut self, docked: bool, up: bool) -> bool {
        let before = *self;
        if docked {
            self.dock = DOCK[up as usize];
        } else {
            self.handheld = if up { (self.handheld + 1).min(MODES.len() - 1) } else { self.handheld.saturating_sub(1) };
        }
        *self != before
    }

    /// what's said on the screen of the one in use
    pub fn told(&self, docked: bool, tall: i32) -> String {
        let mode = self.mode();
        if docked { tf("Na base: {0}p, {1}x", &[&tall, &self.dock]) } else { tf("Portátil: {0} ({1}x, {2} MHz)", &[&t(mode.name), &mode.scale, &mode.mhz]) }
    }

    /// for a photo: the most there is where the console is
    pub fn most(docked: bool) -> u32 {
        if docked { DOCK[1] } else { 3 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_kept_comes_back() {
        for handheld in 0..MODES.len() {
            for dock in DOCK {
                let modes = Modes { handheld, dock };
                assert_eq!(Modes::new(Some(&modes.text()), Some(1), Some(0)), modes);
            }
        }
        // a file somebody wrote on by hand
        assert_eq!(Modes::new(Some("nada disso 9x"), None, None), Modes::default());
        assert_eq!(Modes::new(Some("economico"), None, None), Modes { handheld: 0, dock: 4 });
    }

    #[test]
    fn each_is_told_apart() {
        let all: Vec<String> = (0..3).map(|handheld| Modes { handheld, dock: 3 }.told(false, 720)).collect();
        assert_eq!(all, ["Portátil: Econômico (2x, 307 MHz)", "Portátil: Equilibrado (3x, 384 MHz)", "Portátil: Máximo (3x, 460 MHz)"]);
        assert_eq!(Modes::default().told(true, 1080), "Na base: 1080p, 4x");
    }

    #[test]
    fn older_files_are_understood() {
        let was = |scale, speed| Modes::new(None, scale, speed).mode().key;
        assert_eq!((was(None, None), was(Some(3), Some(2)), was(Some(3), Some(1))), ("maximo", "maximo", "equilibrado"));
        assert_eq!((was(Some(1), Some(2)), was(Some(2), None), was(Some(3), Some(0))), ("economico", "economico", "equilibrado"));
    }

    #[test]
    fn four_times_stays_on_the_dock_and_once_is_nowhere() {
        let mut modes = Modes::default();
        assert_eq!((modes.scale(true), modes.scale(false)), (4, 3));
        assert!(!modes.turn(true, true) && modes.turn(true, false) && modes.scale(true) == 3 && modes.handheld == 2);
        assert!(modes.turn(false, false) && modes.turn(false, false) && !modes.turn(false, false));
        assert_eq!((modes.scale(false), modes.scale(true)), (2, 3));
        assert!(MODES.iter().all(|mode| (2..=3).contains(&mode.scale)));
    }
}
