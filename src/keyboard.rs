//! the Switch's keyboard in place of the one the title draws itself: what's typed on the system's goes into its field w/
//! the title's out of sight, then confirmed. A short text is written where the title keeps its field, one that may be over
//! the field's limit is tapped in key by key, as only the title knows how much fits. ZL brings it up again while the
//! title's is on screen

use std::collections::VecDeque;

const ZL: u64 = 1 << 8;

type Point = (u16, u16);

fn colour(pixels: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = (y * 320 + x) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// whether a 320x240 RGBA bottom screen shows the title's keyboard, on any of its tabs
pub fn showing(pixels: &[u8]) -> bool {
    let points = [(1, 150, 0x522810u32), (1, 191, 0x522810), (28, 205, 0x522810), (40, 154, 0xA66A2B), (55, 180, 0x522810), (73, 204, 0x522810)];
    pixels.len() >= 320 * 240 * 4
        && points.iter().all(|&(x, y, want)| {
            let want = [(want >> 16) as u8, (want >> 8) as u8, want as u8];
            colour(pixels, x, y).iter().zip(want).all(|(&got, want)| got.abs_diff(want) <= 24)
        })
}

fn caps_on(pixels: &[u8]) -> bool {
    let [r, g, b] = colour(pixels, 9, 160);
    r > 220 && g > 180 && b < 90
}

fn shift_on(pixels: &[u8]) -> bool {
    let [r, g, b] = colour(pixels, 62, 160);
    r > 220 && (135..=190).contains(&g) && b > 90
}

/// whether the accents' tab is the one picked, its label area goes light
fn accents_tab(pixels: &[u8]) -> bool {
    let [r, g, _] = colour(pixels, 90, 188);
    r > 200 && g > 120
}

/// whether the first tab is the one picked
fn abc_tab(pixels: &[u8]) -> bool {
    let [r, g, _] = colour(pixels, 10, 188);
    r > 200 && g > 120
}

/// the "1/6" of the accents' pages, one bit per light pixel from (244, 160)
fn first_page(pixels: &[u8]) -> bool {
    let want: [u32; 14] = [0x00000, 0x00000, 0x101C0, 0x901A0, 0x80180, 0xC8180, 0xC8180, 0xCC180, 0xC4180, 0x84180, 0x80180, 0x02180, 0x00000, 0x00000];
    let off: u32 = (0..14)
        .map(|row| {
            let got = (0..20).fold(0u32, |all, x| {
                let [r, g, _] = colour(pixels, 244 + x, 160 + row);
                all | (((r > 170 && g > 140) as u32) << x)
            });
            (got ^ want[row]).count_ones()
        })
        .sum();
    off <= 4
}

/// where the title keeps what its keyboard's field holds, after a word of its class', its own address and its size
/// (the class, where the text goes, room for how many)
const FIELD: [u32; 3] = [0x0090_5F58, 0x0099_4070, 0x21];
/// the chat's is another, which only takes what goes in its line. It lies as far from the save as here, wherever that is
const CHAT: [u32; 3] = [0x0090_5FE4, 0x32CB_D310, 0x41];
/// how wide that line is, and a letter at most: a small one, any other
const LINE: usize = 250;
const WIDE: [usize; 2] = [10, 16];

/// what `step` needs of the title's memory
pub fn read(mut bytes: impl FnMut(u32, &mut [u8])) -> [Vec<u8>; 2] {
    let further = crate::pockets::save(&mut bytes).map_or(0, |save| save.wrapping_sub(crate::pockets::PLAIN));
    [(FIELD, 0), (CHAT, further)].map(|([_, at, room], further)| {
        let at = at.wrapping_add(further);
        let mut out = vec![0u8; 12 + room as usize * 2];
        bytes(at - 12, &mut out);
        // its own address is in there too
        if out[4..8] != at.to_le_bytes() {
            out.fill(0);
        }
        out
    })
}

/// whether a text goes in the chat's line for sure
fn fits(text: &str) -> bool {
    text.chars().map(|c| WIDE[!(c == ' ' || c.is_ascii_lowercase() && !"mw".contains(c)) as usize]).sum::<usize>() <= LINE
}
/// no field takes fewer: the names' eight (by hand only six when they're all wide ones, which is for looks)
const SURE: usize = 8;

/// what the field holds, none when that isn't what's there
fn field(memory: &[Vec<u8>; 2], chat: bool) -> Option<String> {
    let (memory, head) = (&memory[chat as usize], if chat { CHAT } else { FIELD });
    let word = |n: usize| memory.get(n * 4..n * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if [0, 2].iter().any(|&n| word(n) != Some(head[n])) {
        return None;
    }
    let text: Vec<u16> = memory[12..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16(&text).ok()
}

const ABC_TAB: Point = (43, 193);
const MORE_TAB: Point = (122, 193);
const SHIFT: Point = (85, 167);
const SPACE: Point = (162, 167);
const CAPS_ABC: Point = (30, 167);
const CAPS_MORE: Point = (60, 167);
const NEXT_PAGE: Point = (304, 112);
const BACKSPACE: Point = (297, 79);
const CONFIRM: Point = (260, 222);
const CLOSE: Point = (60, 222);

/// whether there's a button to leave it on the left, which the chat's has: it stays up for more after a message
fn closes(pixels: &[u8]) -> bool {
    [(20, 223), (100, 223)].iter().all(|&(x, y)| colour(pixels, x, y).iter().zip([0x9Cu8, 0xEF, 0xEF]).all(|(&got, want)| got.abs_diff(want) <= 32))
}

/// whether the confirm button is lit, which it is once there is something in the field
fn filled(pixels: &[u8]) -> bool {
    let [r, g, b] = colour(pixels, 215, 222);
    r < 190 && g > 205 && b > 200
}

/// the key for a character of the first tab, and whether shift is needed
fn plain(c: char) -> Option<(Point, bool)> {
    let rows: [(u16, u16, &str, &str); 4] = [
        (13, 79, "1234567890-", "!\\#$%^&*()_"),
        (18, 101, "qwertyuiop", "QWERTYUIOP"),
        (22, 123, "asdfghjkl:[]", "ASDFGHJKL;{}"),
        (26, 145, "zxcvbnm,.'/", "ZXCVBNM<>\"?+"),
    ];
    rows.iter().find_map(|&(x, y, lower, upper)| {
        let at = |row: &str| row.chars().position(|key| key == c).map(|n| (x + 25 * n as u16, y));
        at(lower).map(|key| (key, false)).or_else(|| at(upper).map(|key| (key, true)))
    })
}

/// the key for a letter on the first page of accents, and whether it is the capital
fn accented(c: char) -> Option<(Point, bool)> {
    let rows = [(79, "àáâãäåæçè"), (101, "éêëìíîïðñ"), (123, "òóôõöøœùú"), (145, "ûüýÿþß")];
    let lower = c.to_lowercase().next()?;
    rows.iter().find_map(|&(y, row)| row.chars().position(|key| key == lower).map(|n| ((45 + 25 * n as u16, y), lower != c)))
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Tap(Point),
    /// a tap that changes what is shown, given longer to settle
    Turn(Point),
    /// onto the first tab
    Abc,
    /// the text into the field a key was just tapped into
    Write,
    /// shift and caps off before typing
    Clear,
    /// onto the first page of accents, so many tries left
    FirstPage(u8),
    /// what was already in the field goes first, so many keys left
    Erase(u8),
    Confirm,
    /// till the keyboard has left the screen, so many looks left
    Gone(u8),
}

/// a text w/ only what the title has keys for
fn typeable(text: &str) -> String {
    let same = text.chars().map(|c| match c {
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        '\n' => ' ',
        c => c,
    });
    same.filter(|&c| c == ' ' || plain(c).is_some() || accented(c).is_some()).collect()
}

/// the steps that put a short text in at once: any key, for the title to see the field as filled, then the text over it
fn written() -> VecDeque<Step> {
    VecDeque::from([Step::Abc, Step::Erase(40), Step::Tap(plain('a').unwrap().0), Step::Write, Step::Confirm, Step::Gone(40)])
}

/// the steps that type a text
fn steps(text: &str) -> VecDeque<Step> {
    let mut steps = VecDeque::from([Step::Abc, Step::Clear, Step::Erase(40)]);
    let mut more = false;
    for c in text.chars() {
        if c == ' ' {
            steps.push_back(Step::Tap(SPACE));
        } else if let Some((key, shift)) = plain(c) {
            if more {
                steps.push_back(Step::Turn(ABC_TAB));
                more = false;
            }
            if shift {
                steps.push_back(Step::Turn(SHIFT));
            }
            steps.push_back(Step::Tap(key));
        } else if let Some((key, capital)) = accented(c) {
            if !more {
                steps.extend([Step::Turn(MORE_TAB), Step::FirstPage(6)]);
                more = true;
            }
            if capital {
                steps.extend([Step::Turn(CAPS_MORE), Step::Tap(key), Step::Turn(CAPS_MORE)]);
            } else {
                steps.push_back(Step::Tap(key));
            }
        }
    }
    if more {
        steps.push_back(Step::Turn(ABC_TAB));
    }
    steps.extend([Step::Confirm, Step::Gone(40)]);
    steps
}

/// frames a finger stays down and up again, the title reads the screen every other one
const DOWN: u32 = 4;
const UP: u32 = 6;
const SETTLE: u32 = 12;
/// between looks for the keyboard having left
const LEAVING: u32 = 3;
/// after a cancelled one, B for this long and then so long for the title's to leave
const BACK: u32 = 4;
const BACK_WAIT: u32 = 40;
/// cancelled so often in a row, the title's own is left there: it may have a way out only a finger finds
const CANCELS: u32 = 2;
/// how often the screen is looked at for the keyboard coming up
const LOOK: u32 = 4;

/// what the input of this frame belongs to
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// the player's, as it is
    Player,
    /// ours: no buttons, and a finger where given
    Ours(Option<Point>),
    /// ours: B alone
    Back,
}

#[derive(Default)]
pub struct Keyboard {
    queue: VecDeque<Step>,
    finger: Option<(Point, u32)>,
    wait: u32,
    after: u32,
    frame: u32,
    /// looks in a row that found the keyboard
    seen: u32,
    before: u64,
    /// back from the system's keyboard, nothing goes thru till all is let go
    release: bool,
    /// the title's keyboard is being stood in for, not to be shown
    hidden: bool,
    /// what's being put in
    text: String,
    /// the field is the chat's
    chat: bool,
    /// for the title's field: where it goes this frame
    write: Option<(u32, Vec<u8>)>,
    /// frames B stays down yet, and the times in a row nothing was typed
    back: u32,
    cancels: u32,
}

impl Keyboard {
    /// where to put what now
    pub fn take_write(&mut self) -> Option<(u32, Vec<u8>)> {
        self.write.take()
    }

    /// is what's being tapped not the player's doing: only the last tap, on the title's Confirm, should be heard
    pub fn quiet(&self) -> bool {
        self.queue.iter().any(|step| matches!(step, Step::Confirm))
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// `memory` is what `read` gave, `bottom` reads the screen, `ask` brings up the system's keyboard w/ a text to
    /// begin w/ and gives what was typed, none if cancelled
    pub fn step(&mut self, held: u64, memory: &[Vec<u8>; 2], bottom: impl FnOnce() -> Vec<u8>, ask: impl FnOnce(&str) -> Option<String>) -> Input {
        self.frame = self.frame.wrapping_add(1);
        let pressed = held & !self.before;
        self.before = held;
        if self.release {
            self.release = held != 0;
            return Input::Ours(None);
        }
        if let Some((at, left)) = self.finger {
            self.finger = (left > 1).then(|| (at, left - 1));
            if left == 1 {
                self.wait = self.after;
            }
            return Input::Ours(Some(at));
        }
        if self.back > 0 {
            self.back -= 1;
            return Input::Back;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return Input::Ours(None);
        }
        if let Some(step) = self.queue.pop_front() {
            match step {
                Step::Tap(at) | Step::Turn(at) => {
                    self.finger = Some((at, DOWN));
                    self.after = if matches!(step, Step::Turn(_)) { SETTLE } else { UP };
                }
                Step::Write => {
                    // one character in the field, the key just tapped, or this isn't where the title keeps it
                    if field(memory, self.chat).is_some_and(|now| now.chars().count() == 1) {
                        let at = u32::from_le_bytes(memory[self.chat as usize][4..8].try_into().unwrap());
                        self.write = Some((at, self.text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()));
                        self.wait = 2;
                    } else {
                        self.queue = steps(&self.text);
                    }
                }
                Step::Abc | Step::Clear | Step::FirstPage(_) | Step::Erase(_) | Step::Confirm | Step::Gone(_) => {
                    let pixels = bottom();
                    if !showing(&pixels) {
                        self.queue.clear();
                    } else if matches!(step, Step::Abc) {
                        if !abc_tab(&pixels) {
                            self.queue.push_front(Step::Turn(ABC_TAB));
                        }
                    } else if let Step::Erase(left) = step {
                        if left > 0 && filled(&pixels) {
                            self.queue.push_front(Step::Erase(left - 1));
                            self.queue.push_front(Step::Tap(BACKSPACE));
                        }
                    } else if matches!(step, Step::Confirm) {
                        // nothing went in: left for the player to see
                        if filled(&pixels) {
                            self.queue.push_front(Step::Turn(CONFIRM));
                        } else {
                            self.queue.clear();
                        }
                    } else if let Step::Gone(left) = step {
                        if left > 0 {
                            self.queue.push_front(Step::Gone(left - 1));
                            self.wait = LEAVING;
                            // the message is out and it's still here
                            if left % 12 == 0 && closes(&pixels) && !filled(&pixels) {
                                self.queue.push_front(Step::Turn(CLOSE));
                            }
                        }
                    } else if let Step::FirstPage(tries) = step {
                        if tries == 0 {
                            // never got there: stop, these keys would type something else
                            if !(accents_tab(&pixels) && first_page(&pixels)) {
                                self.queue.clear();
                            }
                        } else if !accents_tab(&pixels) {
                            self.queue.push_front(Step::FirstPage(tries - 1));
                            self.queue.push_front(Step::Turn(MORE_TAB));
                        } else if !first_page(&pixels) {
                            self.queue.push_front(Step::FirstPage(tries - 1));
                            self.queue.push_front(Step::Turn(NEXT_PAGE));
                        }
                    } else {
                        if caps_on(&pixels) {
                            self.queue.push_front(Step::Turn(CAPS_ABC));
                        }
                        if shift_on(&pixels) {
                            self.queue.push_front(Step::Turn(SHIFT));
                        }
                    }
                }
            }
            return Input::Ours(None);
        }
        // the steps are over, whatever is on screen is the player's again
        if self.hidden && self.seen >= 2 {
            self.hidden = false;
            // cancelled and B didn't close the title's: the system's again
            if self.cancels > 0 && self.cancels < CANCELS {
                (self.seen, self.hidden) = (1, true);
                self.frame = LOOK;
            }
        }
        let wanted = pressed & ZL != 0;
        if !wanted && !self.frame.is_multiple_of(LOOK) {
            return Input::Player;
        }
        let pixels = bottom();
        let there = showing(&pixels);
        if !wanted {
            // twice in a row, so it has stopped moving, and only once per appearance
            self.seen = if there { self.seen.saturating_add(1) } else { 0 };
            if !there {
                self.cancels = 0;
            }
            // out of sight from the first look, the system's comes up on the next
            self.hidden = self.seen == 1;
            if self.seen != 2 {
                return Input::Player;
            }
        } else if !there {
            return Input::Player;
        } else {
            self.seen = 2;
        }
        if wanted {
            self.cancels = 0;
        }
        self.chat = closes(&pixels) && field(memory, true).is_some();
        let before = field(memory, self.chat).unwrap_or_default();
        self.text = ask(&before).map(|text| typeable(&text)).unwrap_or_default();
        // a message's end that wouldn't go in, the title would leave it out as well
        while self.chat && !fits(&self.text) {
            self.text.pop();
        }
        if !self.text.is_empty() {
            self.queue = if (self.chat || self.text.chars().count() <= SURE) && field(memory, self.chat).is_some() { written() } else { steps(&self.text) };
            self.hidden = true;
            self.cancels = 0;
        } else {
            // cancelled: out of the title's too where B does that
            self.cancels += 1;
            self.hidden = self.cancels < CANCELS;
            if self.hidden && closes(&pixels) {
                self.queue = VecDeque::from([Step::Turn(CLOSE), Step::Gone(40)]);
            } else {
                (self.back, self.wait) = if self.hidden { (BACK, BACK_WAIT) } else { (0, 0) };
            }
        }
        self.release = true;
        Input::Ours(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every screen captured from the title: the keyboard on it or not
    #[test]
    fn only_the_keyboard_screens_are_taken_for_it() {
        let Ok(list) = std::env::var("SCREENS") else { return };
        let mut wrong = 0;
        for entry in list.split_whitespace() {
            let (path, want) = entry.split_once('=').unwrap();
            if showing(&std::fs::read(path).unwrap()[400 * 240 * 4..]).to_string() != want {
                println!("{path}: not {want}");
                wrong += 1;
            }
        }
        println!("{} screens, {wrong} wrong", list.split_whitespace().count());
        assert_eq!(wrong, 0);
    }

    #[test]
    fn a_character_without_a_key_is_left_out() {
        assert_eq!(typeable("🙂€=é’ B"), "é' B");
        assert_eq!(steps("a").len(), steps("").len() + 1);
    }
}
