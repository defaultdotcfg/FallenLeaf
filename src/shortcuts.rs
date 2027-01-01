//! buttons for what the bottom screen only has as icons: a press is turned into a tap when the menu is recognized
//! the screen is only looked at when one of these buttons goes down, otherwise the title gets the button as it is

const L: u64 = 1 << 6;
const R: u64 = 1 << 7;
const ZL: u64 = 1 << 8;
const ZR: u64 = 1 << 9;
const PLUS: u64 = 1 << 10;
const MINUS: u64 = 1 << 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Map,
    /// the map w/ the list of residents and buildings open
    Legend,
    /// the tabs and the chat's icon w/ anything between them, or nothing: the street's map, indoors
    Bare,
    Chat,
    Pockets,
    Designs,
    Catalog,
    /// the red tab, the fourth: only there once the title gives the player a card
    Card,
}

type Point = (usize, usize, u32);

/// all but `spare` of the points are within `near` of their colour (0xRRGGBB)
fn matches(pixels: &[u8], points: &[Point], near: u8, spare: usize) -> bool {
    let off = points.iter().filter(|&&(x, y, colour)| {
        let at = (y * 320 + x) * 4;
        let want = [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8];
        (0..3).any(|i| pixels[at + i].abs_diff(want[i]) > near)
    });
    off.count() <= spare
}

/// the three tabs along the top. On the first days the cloth is still where the last two will be
fn tabs(pixels: &[u8]) -> bool {
    let tab = |x: usize, colour: u32| matches(pixels, &[(x, 8, colour)], 32, 0) || check(&pixels[(8 * 320 + x) * 4..]);
    matches(pixels, &[(10, 8, 0x7BDB00)], 32, 0) && tab(62, 0xFF69CE) && tab(112, 0x6365FF)
}

/// the orange button that closes a menu
fn closes(pixels: &[u8]) -> bool {
    matches(pixels, &[(310, 8, 0xFFA663)], 32, 0)
}

/// the tabs are there to be opened, wherever it is: the player's free to walk
pub fn walks(pixels: &[u8]) -> bool {
    pixels.len() >= 320 * 240 * 4 && tabs(pixels) && !closes(pixels)
}

/// which menu a 320x240 RGBA bottom screen shows, none when unsure
pub fn menu(pixels: &[u8]) -> Option<Menu> {
    if pixels.len() < 320 * 240 * 4 {
        return None;
    }
    let is = |points: &[Point], near, spare| matches(pixels, points, near, spare);
    if is(&[(20, 223, 0x9CEFEF), (100, 223, 0x9CEFEF), (3, 130, 0xDEA252), (316, 130, 0xA56D31)], 32, 0) {
        return Some(Menu::Chat);
    }
    if !tabs(pixels) {
        return None;
    }
    if closes(pixels) {
        if is(&[(4, 100, 0x31AE42), (3, 130, 0x31AE42), (316, 130, 0x29AE39), (4, 200, 0x21A030)], 44, 1) {
            return Some(Menu::Pockets);
        }
        if is(&[(4, 100, 0xFF75A5), (3, 130, 0xF769BD), (316, 130, 0xF76DB5), (4, 200, 0xFF7DB5)], 48, 1) {
            return Some(Menu::Designs);
        }
        // the band under the three kinds, the grid slides w/ the page
        if is(&[(3, 60, 0x6BCFFF), (3, 66, 0x4A92EF), (100, 60, 0x6BCFFF), (40, 68, 0x4A92EF)], 32, 0) {
            return Some(Menu::Catalog);
        }
        // its own two pages, orange and purple
        if is(&[(20, 48, 0xF76D10), (60, 38, 0xF76D10), (150, 48, 0xF76D10), (170, 48, 0xBD4184), (190, 40, 0xBD4184), (300, 48, 0xBD4184)], 20, 1) {
            return Some(Menu::Card);
        }
        return None;
    }
    // a name's letters may lie under one of them
    if is(&[(308, 60, 0xFFAE18), (308, 190, 0xFFBA29), (262, 60, 0xEFDFCE), (197, 60, 0xEFDFCE)], 32, 1) {
        return Some(Menu::Legend);
    }
    if is(&[(262, 60, 0xFFAE18), (262, 180, 0xFFA618), (308, 60, 0xF7DF94)], 32, 0) {
        return Some(Menu::Map);
    }
    is(&[(160, 221, 0x088E42), (160, 230, 0x088E42)], 32, 0).then_some(Menu::Bare)
}

/// the yellow check behind the dialogs and the menus
pub fn check(pixel: &[u8]) -> bool {
    let [r, g, b] = [pixel[0], pixel[1], pixel[2]];
    r >= 232 && (180..=245).contains(&g) && (90..=205).contains(&b) && r >= g && (25..=115).contains(&g.saturating_sub(b))
}

/// the plaid of the title's own dialogs, in colours that change all the time: the same again every 68 pixels once it's
/// blurred a bit. The version's written over its first rows
fn plaid(pixels: &[u8]) -> bool {
    const AGAIN: usize = 68 / 4;
    let (mut low, mut high) = ([u32::MAX; 3], [0; 3]);
    for y in (28..=232).step_by(8) {
        // 4x8 pixels each, two side by side make a spot
        let mut sums = [[0u32; 3]; 80];
        for row in y..y + 8 {
            for (x, pixel) in pixels[row * 320 * 4..][..320 * 4].chunks_exact(4).enumerate() {
                (0..3).for_each(|i| sums[x / 4][i] += pixel[i] as u32);
            }
        }
        let spot = |n: usize, i: usize| (sums[n][i] + sums[n + 1][i]) / 64;
        for n in 0..79 {
            for i in 0..3 {
                if n + AGAIN < 79 && spot(n, i).abs_diff(spot(n + AGAIN, i)) > 13 {
                    return false;
                }
                (low[i], high[i]) = (low[i].min(spot(n, i)), high[i].max(spot(n, i)));
            }
        }
    }
    (0..3).any(|i| high[i] - low[i] > 24)
}

/// whether a bottom screen has nothing on it: one colour all over, or only the cloth behind the dialogs
pub fn blank(pixels: &[u8]) -> bool {
    if pixels.len() < 320 * 240 * 4 {
        return false;
    }
    let (mut flat, mut cloth) = (true, true);
    for y in (1..240).step_by(3) {
        for x in (1..320).step_by(3) {
            let at = (y * 320 + x) * 4;
            flat &= (0..3).all(|i| pixels[at + i].abs_diff(pixels[(320 + 1) * 4 + i]) <= 8);
            cloth &= check(&pixels[at..]);
        }
    }
    flat || cloth || plaid(pixels)
}

/// lying or sitting down the tabs go away and only the cloth stays, w/ the pad's cross and the button to speak on it: all of
/// that has buttons, so there's nothing to see
pub fn resting(pixels: &[u8]) -> bool {
    // (the tabs and the corner's button slide in and out)
    let icon = |x: usize, y: usize| y < 34 || (y > 162 && x < 58) || (y > 210 && (96..224).contains(&x)) || (y > 200 && x > 282);
    pixels.len() >= 320 * 240 * 4 && (1..240).step_by(3).all(|y| (1..320).step_by(3).filter(|&x| !icon(x, y)).all(|x| check(&pixels[(y * 320 + x) * 4..])))
}

/// how many tabs there are to go thru, the red one comes later than the other three
fn tab_count(pixels: &[u8]) -> i32 {
    if matches(pixels, &[(202, 8, 0xE73431)], 40, 0) { 4 } else { 3 }
}

/// where to tap for a button on a menu w/ so many tabs
pub fn tap(menu: Menu, button: u64, tabs: i32) -> Option<(u16, u16)> {
    use Menu::*;
    // the tabs, left to right
    let tabs = if menu == Card { 4 } else { tabs };
    let tab = |n: i32| (28 + 50 * n.rem_euclid(tabs) as u16, 10);
    let at = match menu {
        Pockets => 0,
        Designs => 1,
        Card => 3,
        _ => 2,
    };
    match (menu, button) {
        (Map, ZL) => Some((266, 122)),
        (Legend, ZL) => Some((307, 122)),
        (Map | Legend | Bare, MINUS) => Some((160, 228)),
        (Chat, ZR) => Some((60, 223)),
        (Pockets | Designs | Catalog | Card, L) => Some(tab(at - 1)),
        (Pockets | Designs | Catalog | Card, R) => Some(tab(at + 1)),
        // the catalog's pages, the pad already goes thru its three kinds
        (Catalog, ZL) => Some((36, 217)),
        (Catalog, ZR) => Some((284, 217)),
        _ => None,
    }
}

/// the legend's arrow to its next page, green when there is one, and the one back
const NEXT: (u16, u16) = (270, 186);
const BACK: (u16, u16) = (220, 186);

fn more(pixels: &[u8]) -> bool {
    [(255, 186), (285, 186)].into_iter().all(|(x, y): (usize, usize)| {
        let pixel = &pixels[(y * 320 + x) * 4..];
        pixel[0] < 110 && pixel[1] > 160 && pixel[2] < 110
    })
}

/// from one tap to the next
const PAUSE: u32 = 10;

/// how long a tap lasts, the title reads the screen every other frame
const FRAMES: u32 = 4;

#[derive(Default)]
pub struct Shortcuts {
    before: u64,
    /// buttons turned into a tap, kept from the title till let go
    taken: u64,
    tapping: Option<((u16, u16), u32)>,
    /// where to tap once − is let go: w/ + it leaves the port
    minus: Option<(u16, u16)>,
    /// taps still to come, and the frames till the next one
    later: Vec<(u16, u16)>,
    pause: u32,
    /// how far into the legend's pages it is
    pages: usize,
}

impl Shortcuts {
    /// what's held and, during a tap, where. `bottom` reads the screen, only called on a press that may need it
    pub fn step(&mut self, held: u64, bottom: impl FnOnce() -> Vec<u8>) -> (u64, Option<(u16, u16)>) {
        let pressed = held & !self.before & (L | R | ZL | ZR | MINUS);
        self.before = held;
        self.taken &= held;
        if held & PLUS != 0 {
            self.minus = None;
        }
        if held & MINUS == 0 && self.tapping.is_none() {
            self.tapping = self.minus.take().map(|at| (at, FRAMES));
        }
        if self.tapping.is_none() && !self.later.is_empty() {
            self.pause -= 1;
            if self.pause == 0 {
                self.tapping = Some((self.later.remove(0), FRAMES));
                self.pause = PAUSE;
            }
        }
        if pressed != 0 && self.tapping.is_none() && self.later.is_empty() {
            let button = pressed & pressed.wrapping_neg();
            let pixels = bottom();
            let menu = menu(&pixels);
            if let Some(mut at) = menu.and_then(|menu| tap(menu, button, tab_count(&pixels))) {
                self.taken |= button;
                // the legend's pages, one after the other, and closed after the last. The title opens it where it was
                // left, so it's taken back to the first
                if (menu, button) == (Some(Menu::Legend), ZL) {
                    if more(&pixels) {
                        self.pages += 1;
                        at = NEXT;
                    } else if self.pages > 0 {
                        self.later = vec![BACK; self.pages - 1];
                        self.later.push(at);
                        (self.pages, self.pause, at) = (0, PAUSE, BACK);
                    }
                } else if menu == Some(Menu::Map) {
                    self.pages = 0;
                }
                match button {
                    MINUS => self.minus = Some(at).filter(|_| held & PLUS == 0),
                    _ => self.tapping = Some((at, FRAMES)),
                }
            }
        }
        let touch = self.tapping.map(|(at, _)| at);
        self.tapping = self.tapping.and_then(|(at, left)| (left > 1).then(|| (at, left - 1)));
        (held & !self.taken, touch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every screen captured from the title, by name, told apart
    #[test]
    fn the_captured_screens_are_told_apart() {
        let Ok(list) = std::env::var("SCREENS") else { return };
        let mut wrong = 0;
        for entry in list.split_whitespace() {
            let (path, want) = entry.split_once('=').unwrap();
            let got = format!("{:?}", menu(&std::fs::read(path).unwrap()[400 * 240 * 4..]));
            if got != want {
                println!("{path}: {got}, not {want}");
                wrong += 1;
            }
        }
        println!("{} screens, {wrong} wrong", list.split_whitespace().count());
        assert_eq!(wrong, 0);
    }

    /// the captured screens w/ nothing on them, and no other
    #[test]
    fn the_empty_screens_are_found() {
        let Ok(list) = std::env::var("SCREENS") else { return };
        for entry in list.split_whitespace() {
            let (path, _) = entry.split_once('=').unwrap();
            if blank(&std::fs::read(path).unwrap()[400 * 240 * 4..]) {
                println!("vazia {path}");
            }
        }
    }

    #[test]
    fn l_and_r_go_around_the_tabs_there_are() {
        assert_eq!((tap(Menu::Catalog, R, 3), tap(Menu::Catalog, R, 4)), (Some((28, 10)), Some((178, 10))));
        assert_eq!((tap(Menu::Pockets, L, 4), tap(Menu::Card, R, 4), tap(Menu::Card, L, 4)), (Some((178, 10)), Some((28, 10)), Some((128, 10))));
    }

    #[test]
    fn a_press_taps_and_is_kept_from_the_title_till_let_go() {
        let mut shortcuts = Shortcuts::default();
        // an unknown screen: the button goes thru
        assert_eq!(shortcuts.step(R, || vec![0; 320 * 240 * 4]), (R, None));
        assert_eq!(shortcuts.step(0, || unreachable!()), (0, None));
        // other buttons never look at the screen
        assert_eq!(shortcuts.step(1, || unreachable!()), (1, None));
    }

    /// the tabs and the chat's icon alone, like indoors
    fn indoors() -> Vec<u8> {
        let mut out = vec![0; 320 * 240 * 4];
        for (x, y, c) in [(10, 8, 0x7BDB00u32), (62, 8, 0xFF69CE), (112, 8, 0x6365FF), (160, 221, 0x088E42), (160, 230, 0x088E42)] {
            out[(y * 320 + x) * 4..][..3].copy_from_slice(&c.to_be_bytes()[1..]);
        }
        out
    }

    #[test]
    fn minus_let_go_is_the_chat_unless_plus_went_down_w_it() {
        let mut shortcuts = Shortcuts::default();
        assert_eq!(shortcuts.step(MINUS, indoors), (0, None));
        assert_eq!(shortcuts.step(0, || unreachable!()), (0, Some((160, 228))));
        (0..FRAMES).for_each(|_| drop(shortcuts.step(0, || unreachable!())));
        assert_eq!(shortcuts.step(MINUS, indoors), (0, None));
        assert_eq!(shortcuts.step(MINUS | PLUS, || unreachable!()), (PLUS, None));
        assert_eq!(shortcuts.step(0, || unreachable!()), (0, None));
        // on any other screen it's the title's
        assert_eq!(shortcuts.step(MINUS, || vec![0; 320 * 240 * 4]), (MINUS, None));
    }

    /// a screen w/ the legend open, painted where it's looked at, w/ a next page or not
    fn legend(next: bool) -> Vec<u8> {
        let mut pixels = vec![0; 320 * 240 * 4];
        let source = std::env::var(if next { "LEGEND1" } else { "LEGEND2" });
        if let Ok(path) = source {
            pixels.copy_from_slice(&std::fs::read(path).unwrap()[400 * 240 * 4..]);
        }
        pixels
    }

    #[test]
    fn the_legend_goes_thru_its_pages_and_closes() {
        if std::env::var("LEGEND1").is_err() { return }
        let mut shortcuts = Shortcuts::default();
        let mut press = |next: bool| {
            let mut taps = Vec::new();
            for frame in 0..60 {
                let (held, touch) = shortcuts.step(if frame < 5 { ZL } else { 0 }, || legend(next));
                assert_eq!(held, 0);
                if taps.last() != Some(&touch) { taps.push(touch); }
            }
            taps.into_iter().flatten().collect::<Vec<_>>()
        };
        assert_eq!(press(true), [NEXT]);
        assert_eq!(press(false), [BACK, (307, 122)]);
        // a town w/ one page only, and one w/ three
        assert_eq!(press(false), [(307, 122)]);
        assert_eq!((press(true), press(true)), (vec![NEXT], vec![NEXT]));
        assert_eq!(press(false), [BACK, BACK, (307, 122)]);
    }
}
