//! the menu b4 the game: whose save to play, new ones, backups, a resident's looks and whether there's a newer port
use crate::canvas::{inside, Canvas, Rect, Side};
use crate::modes::{Modes, MODES};
use crate::portrait::{Part, Portraits};
use crate::profiles::{Backup, Profile, Shelf};
use crate::making::{Drawn, Making, MAP, NAMES, STEPS};
use crate::save::{Clothes, Looks, Resident, OWN, STARTERS};
use crate::words::{self, known, t, tf};
use crate::town::{fit, stir, Draw, Kit, Mark, VILLAGERS};

/// what the looks' page changes: 1 for a woman, the save's own five, then which of the starters are worn
pub type Choice = [u8; 9];
pub const KINDS: Choice = { let [a, b, c, d, e] = crate::save::KINDS; [2, a, b, c, d, e, STARTERS[0].len() as u8, STARTERS[1].len() as u8, STARTERS[2].len() as u8] };
/// the first row of clothes
/// how many times their size the marks of the title's map go, nearly as large to the map as there
const ICON: i32 = 3;
const WEAR: usize = 6;
/// the rows' top, how far apart and how high they are
const ROWS: (i32, i32, i32) = (160, 48, 42);
const TABS: [(&str, Rect); 2] = [("Personagem", [560, 104, 332, 44]), ("Roupas", [908, 104, 332, 44])];

fn choice(one: &Resident) -> Choice {
    let ([a, b, c, d, e], [f, g, h]) = (one.looks, one.clothes);
    [one.woman as u8, a, b, c, d, e, f, g, h]
}

pub fn split([woman, a, b, c, d, e, clothes @ ..]: Choice) -> (Looks, bool, Clothes) {
    ([a, b, c, d, e], woman == 1, clothes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L,
    R,
    ZL,
    ZR,
    Plus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Play(Profile),
    Leave,
    /// is there a newer one? the answer goes to `say`
    Look,
    /// the console's keyboard: what it's for and what's written so far, the answer goes to `typed`
    Type(&'static str, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Pick(usize),
    New,
    Play,
    Dress,
    Keep,
    Restore,
    Remove,
    News,
    Leave,
    /// how the game is drawn in handheld mode, the next one
    Power,
    /// the menu's language, the next one
    Tongue,
    /// a row of the backups, and that row's way out for good
    Backup(usize),
    Discard(usize),
    /// a feature's whole row
    Row(usize),
    /// a finger on one of its arrows
    Turn(usize, bool),
    /// one of the pictures under the rows
    Try(usize, u8),
    Save,
    /// out of the looks, changed or not
    Undress,
    Close,
    Yes,
    /// the looks' page: the body or the clothes
    Tab(bool),
    /// a new profile that starts w/ the title's own first day
    Scratch,
    /// a town made here, step by step
    Guided,
    Write,
    Next,
    Back,
    /// the map after or b4 this one
    Another(bool),
    Species(bool),
    /// one of the villagers on the page, and one of the chosen
    Friend(usize),
    Seat(usize),
    /// villagers by chance
    Draw,
}

enum Page {
    Home,
    Backups(Vec<Backup>),
    Looks { resident: usize, looks: Choice, row: usize },
    /// how a new profile is to begin
    Ways,
    Making(Box<Making>),
}

/// something said over a page, what a yes does and where the outline was
struct Modal {
    text: String,
    yes: Option<Do>,
    back: Do,
}

struct Button {
    rect: Rect,
    does: Do,
    label: String,
    on: bool,
}

fn button(rect: Rect, does: Do, label: &'static str, on: bool) -> Button {
    Button { rect, does, label: t(label).to_owned(), on }
}

const GREEN: u32 = 0x3E9B5C;
const DARK: u32 = 0x5B4636;
/// on a card, and right on the check, which takes a darker one
const SOFT: u32 = 0x7D6853;
const FAINT: u32 = 0x634D3A;
const CREAM: u32 = 0xFFF9E8;
const EDGE: u32 = 0xE9D6AC;
const ORANGE: u32 = 0xF57C00;
/// what the outline is around, filled
const WARM: u32 = 0xFFE4BC;
const RED: u32 = 0xC9493C;
/// cards on the left that fit
const CARDS: usize = 4;
/// a man's and a woman's colour
const SIGNS: [u32; 2] = [0x2F6FB5, 0xC64B7C];
const FEATURES: [&str; 9] = ["Sexo", "Penteado", "Cor do cabelo", "Rosto", "Cor dos olhos", "Cor de pele", "Camiseta", "Meias", "Sapatos"];
/// the backups' part of the screen, and a row's height in it
const LIST: Rect = [140, 112, 1000, 492];
const EACH: i32 = 82;
/// down on the left, beside what the buttons do
const POWER: Rect = [44, 683, 506, 30];
/// how many looks at the clock an arrow stays lit
const FLASH: u32 = 8;

pub struct Launcher {
    pub modes: Modes,
    /// whether the console is on the dock
    pub docked: bool,
    shelf: Shelf,
    profiles: Vec<Profile>,
    page: Page,
    modal: Option<Modal>,
    picked: usize,
    /// what the outline is on
    focus: Do,
    /// the first card there's room for
    first: usize,
    /// how far down the backups are, and where that's going
    scroll: (f32, f32),
    /// the arrow just used: its row, which one, and how long it's still lit
    flash: Option<(usize, bool, u32)>,
    portraits: Option<Portraits>,
    version: &'static str,
    changed: bool,
    /// the backup a yes is about
    chosen: Option<Backup>,
    /// what new towns are made of, and the title's own map maker
    maker: Option<(Kit, Draw)>,
    luck: u64,
}

/// `2026-12-27_12-05-33_perfil2_antes-do-visual` for people
fn told(name: &str) -> (String, String) {
    let mut parts = name.splitn(4, '_');
    let (day, time) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let (who, why) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let day: Vec<&str> = day.split('-').collect();
    let time: Vec<&str> = time.split('-').collect();
    if day.len() != 3 || time.len() < 2 {
        return (name.to_owned(), String::new());
    }
    let why = match why.split('-').take(3).collect::<Vec<_>>().join("-") {
        why if why.starts_with("antes-do-visual") => "antes de mudar o visual",
        why if why.starts_with("antes-de-restaurar") => "antes de restaurar",
        why if why.starts_with("apagado") => "perfil apagado",
        _ => "feito por você",
    };
    let who = who.strip_prefix("perfil").map_or(who.to_owned(), |number| tf("Perfil {0}", &[&number]));
    (tf("{2}/{1}/{0} às {3}:{4}", &[&day[0], &day[1], &day[2], &time[0], &time[1]]), format!("{who}, {}", t(why)))
}

impl Launcher {
    /// `last` is the number of the profile played last
    pub fn new(shelf: Shelf, portraits: Option<Portraits>, version: &'static str, last: Option<u32>, maker: Option<(Kit, Draw)>, luck: u64) -> Launcher {
        shelf.mend();
        let profiles = shelf.profiles();
        let picked = profiles.iter().position(|profile| profile.number == last).unwrap_or(0);
        Launcher {
            modes: Modes::default(), docked: false,
            shelf, profiles, page: Page::Home, modal: None, picked, focus: Do::Play, first: (picked + 2).saturating_sub(CARDS),
            scroll: (0.0, 0.0), flash: None, portraits, version, changed: true, chosen: None, maker, luck,
        }
    }

    /// onto the dock or off it
    pub fn moved(&mut self, docked: bool) {
        (self.docked, self.changed) = (docked, true);
    }

    fn profile(&self) -> &Profile {
        &self.profiles[self.picked.min(self.profiles.len() - 1)]
    }

    /// true once after something changed. Called each frame: what moves by itself moves on here
    pub fn stale(&mut self) -> bool {
        stir(&mut self.luck);
        let (now, to) = self.scroll;
        if now != to {
            let next = now + (to - now) * 0.35;
            self.scroll.0 = if (to - next).abs() < 1.0 { to } else { next };
            self.changed = true;
        }
        if let Some((.., left)) = &mut self.flash {
            *left -= 1;
            if *left == 0 {
                (self.flash, self.changed) = (None, true);
            }
        }
        std::mem::take(&mut self.changed)
    }

    pub fn say(&mut self, text: impl Into<String>) {
        let back = self.modal.take().map_or(self.focus, |modal| modal.back);
        (self.modal, self.focus, self.changed) = (Some(Modal { text: known(text.into()), yes: None, back }), Do::Close, true);
    }

    fn ask(&mut self, text: impl Into<String>, yes: Do) {
        // on no, a second press of A changes nothing
        (self.modal, self.focus) = (Some(Modal { text: known(text.into()), yes: Some(yes), back: self.focus }), Do::Close);
    }

    fn home(&mut self, focus: Do) {
        self.profiles = self.shelf.profiles();
        self.picked = self.picked.min(self.profiles.len() - 1);
        self.first = self.first.min((self.profiles.len() + 1).saturating_sub(CARDS));
        (self.page, self.modal, self.focus) = (Page::Home, None, focus);
    }

    /// whether the looks on the screen aren't the save's
    fn unsaved(&self) -> bool {
        matches!(self.page, Page::Looks { resident, looks, .. } if !self.profile().residents.iter().any(|one| one.index == resident && choice(one) == looks))
    }

    fn row_rect(&self, n: usize) -> Rect {
        [LIST[0], LIST[1] + 6 + n as i32 * EACH - self.scroll.0 as i32, LIST[2] - 26, 70]
    }

    fn modal_buttons(modal: &Modal) -> Vec<Button> {
        let button = |rect, does, label| button(rect, does, label, true);
        match modal.yes {
            Some(_) => vec![button([360, 466, 270, 68], Do::Close, "Não"), button([650, 466, 270, 68], Do::Yes, "Sim")],
            None => vec![button([505, 466, 270, 68], Do::Close, "OK")],
        }
    }

    fn page_buttons(&self) -> Vec<Button> {
        match &self.page {
            Page::Home => {
                let profile = self.profile();
                let mut all: Vec<Button> = (self.first..(self.first + CARDS).min(self.profiles.len() + 1))
                    .map(|n| {
                        let rect = [48, 116 + (n - self.first) as i32 * 134, 470, 116];
                        if n < self.profiles.len() { button(rect, Do::Pick(n), "", true) } else { button(rect, Do::New, "+  Novo perfil", true) }
                    })
                    .collect();
                let seen = profile.trouble.is_none() && !profile.residents.is_empty();
                all.push(button([580, 432, 640, 72], Do::Play, "Jogar", true));
                if self.maker.is_some() && profile.trouble.is_none() && profile.residents.is_empty() {
                    all.push(button([580, 524, 308, 56], Do::Guided, "Montar cidade", true));
                } else {
                    all.push(button([580, 524, 308, 56], Do::Dress, "Mudar visual", seen));
                }
                all.push(button([912, 524, 308, 56], Do::Keep, "Fazer backup", profile.played()));
                all.push(button([580, 598, 308, 56], Do::Restore, "Restaurar backup", true));
                all.push(button([912, 598, 308, 56], Do::Remove, "Apagar perfil", profile.played() || profile.number.is_some()));
                all.push(button([830, 28, 230, 52], Do::News, "Atualizações", true));
                all.push(button([1084, 28, 136, 52], Do::Leave, "Sair", true));
                all.push(button([658, 28, 156, 52], Do::Tongue, words::TONGUES[words::now()].1, true));
                all.push(button(POWER, Do::Power, "", true));
                all
            }
            Page::Backups(list) => (0..list.len())
                .flat_map(|n| {
                    let row = self.row_rect(n);
                    [button([row[0] + row[2] - 110, row[1] + 14, 92, 42], Do::Discard(n), "Apagar", true), button(row, Do::Backup(n), "", true)]
                })
                .filter(|button| button.rect[1] + button.rect[3] > LIST[1] && button.rect[1] < LIST[1] + LIST[3])
                .chain([button([505, 614, 270, 50], Do::Close, "Voltar", true)])
                .collect(),
            Page::Looks { looks, row, .. } => {
                let mut all = Self::dress_buttons(*looks, *row);
                all.push(button([560, 594, 326, 60], Do::Undress, "Cancelar", true));
                all.push(button([914, 594, 326, 60], Do::Save, "Salvar", true));
                all
            }
            Page::Ways => vec![
                button([140, 180, 1000, 150], Do::Guided, "", true),
                button([140, 370, 1000, 150], Do::Scratch, "", true),
                button([505, 594, 270, 60], Do::Close, "Voltar", true),
            ],
            Page::Making(making) => self.making_buttons(making),
        }
    }

    /// the rows of the tab a row is in
    fn tab(row: usize) -> std::ops::Range<usize> {
        if row < WEAR { 0..WEAR } else { WEAR..FEATURES.len() }
    }

    fn feature_rect(n: usize) -> Rect {
        [560, ROWS.0 + (n - Self::tab(n).start) as i32 * ROWS.1, 680, ROWS.2]
    }

    /// where the pictures under the rows are
    fn piece_rect(row: usize, n: usize) -> Rect {
        [560 + (n % 7) as i32 * 98, if row < WEAR { 478 } else { 366 } + (n / 7) as i32 * 104, 88, 88]
    }

    fn dress_buttons(looks: Choice, row: usize) -> Vec<Button> {
        let mut all: Vec<Button> = TABS.iter().enumerate().map(|(n, (name, rect))| button(*rect, Do::Tab(n == 1), name, true)).collect();
        for n in Self::tab(row) {
            let [left, y, width, height] = Self::feature_rect(n);
            let on = looks[n] != OWN;
            all.push(button([930, y + 1, 60, height - 2], Do::Turn(n, false), "‹", on));
            all.push(button([1172, y + 1, 60, height - 2], Do::Turn(n, true), "›", on));
            if n == 0 {
                all.push(button([992, y, 88, height], Do::Try(0, 0), "", true));
                all.push(button([1082, y, 88, height], Do::Try(0, 1), "", true));
            }
            all.push(button([left, y, width, height], Do::Row(n), "", true));
        }
        for (n, value) in Self::near(row, looks).into_iter().enumerate() {
            all.push(button(Self::piece_rect(row, n), Do::Try(row, value), "", true));
        }
        all
    }

    fn making_buttons(&self, making: &Making) -> Vec<Button> {
        let mut all = Vec::new();
        let (back, next) = if (4..=5).contains(&making.step) { ([730, 594, 245, 60], [995, 594, 245, 60]) } else { ([560, 594, 326, 60], [914, 594, 326, 60]) };
        match making.step {
            0 | 1 => all.push(button([340, 300, 600, 96], Do::Write, "", true)),
            2 => {
                for n in 0..2 {
                    let y = 250 + n as i32 * 110;
                    all.push(button([690, y + 8, 80, 68], Do::Turn(n, false), "‹", true));
                    all.push(button([900, y + 8, 80, 68], Do::Turn(n, true), "›", true));
                    all.push(button([300, y, 690, 84], Do::Row(n), "", true));
                }
            }
            3 => all.extend(Self::dress_buttons(making.looks, making.row)),
            4 => {
                all.push(button([730, 210, 245, 70], Do::Another(false), "‹  Anterior", making.at > 0));
                all.push(button([995, 210, 245, 70], Do::Another(true), if making.at + 1 < making.maps.len() { "Próximo  ›" } else { "Sortear  ›" }, true));
            }
            6 => {
                all.push(button([490, 104, 70, 60], Do::Species(false), "‹", true));
                all.push(button([1170, 104, 70, 60], Do::Species(true), "›", true));
                if let Some((kit, _)) = &self.maker {
                    for (n, who) in making.listed(kit).into_iter().enumerate() {
                        all.push(button([490 + (n % 4) as i32 * 190, 180 + (n / 4) as i32 * 66, 180, 56], Do::Friend(who), "", true));
                    }
                }
                all.extend((0..making.friends.len()).map(|n| button(Self::seat_rect(n), Do::Seat(n), "", true)));
                all.push(button([48, 594, 412, 60], Do::Draw, "Sortear (Y)", true));
            }
            _ => {}
        }
        all.push(button(back, Do::Back, if making.step == 0 { "Cancelar" } else { "Voltar" }, true));
        let label = match making.step { 4 => "Usar este", 7 => "Criar cidade", _ => "Avançar" };
        let ready = match making.step { 0 => !making.name.is_empty(), 1 => !making.town.is_empty(), _ => true };
        all.push(button(next, Do::Next, label, ready));
        all
    }

    fn seat_rect(n: usize) -> Rect {
        [48, 108 + n as i32 * 92, 400, 80]
    }

    fn buttons(&self) -> Vec<Button> {
        self.modal.as_ref().map_or_else(|| self.page_buttons(), Self::modal_buttons)
    }

    /// what the pad's buttons do here
    fn guide(&self) -> Vec<(&'static str, &'static str)> {
        match (&self.modal, &self.page) {
            (Some(Modal { yes: Some(_), .. }), _) => vec![("A", "Confirmar"), ("B", "Cancelar")],
            (Some(_), _) => vec![("A/B", "Fechar")],
            (_, Page::Home) => vec![("A", "Confirmar"), ("Y", "Atualizações"), ("+", "Sair")],
            (_, Page::Backups(_)) => vec![("A", "Restaurar"), ("X", "Apagar backup"), ("B", "Voltar")],
            (_, Page::Looks { .. }) => {
                let mut all = vec![("L/R", "Trocar de aba"), ("←/→", "Alterar"), ("A/X", "Salvar"), ("B", "Cancelar")];
                if self.profile().residents.len() > 1 {
                    all.push(("ZL/ZR", "Outro morador"));
                }
                all
            }
            (_, Page::Ways) => vec![("A", "Confirmar"), ("B", "Voltar")],
            (_, Page::Making(making)) => match making.step {
                0 | 1 => vec![("A", "Confirmar"), ("X", "Avançar"), ("B", "Voltar")],
                2 => vec![("←/→", "Alterar"), ("X", "Avançar"), ("B", "Voltar")],
                3 => vec![("L/R", "Trocar de aba"), ("←/→", "Alterar"), ("A/X", "Avançar"), ("B", "Voltar")],
                4 => vec![("←/→", "Trocar de mapa"), ("A/X", "Usar este"), ("B", "Voltar")],
                5 => vec![("Direcional", "Mover a barraca"), ("A/X", "Avançar"), ("B", "Voltar")],
                6 => vec![("Y", "Sortear"), ("L/R", "Outra espécie"), ("A", "Escolher ou tirar"), ("X", "Avançar"), ("B", "Voltar")],
                _ => vec![("A/X", "Criar cidade"), ("B", "Voltar")],
            },
        }
    }

    /// as many values of that feature as there's room for, the one it has in the middle
    fn near(row: usize, looks: Choice) -> Vec<u8> {
        if looks[row] == OWN {
            return vec![OWN];
        }
        let kinds = KINDS[row] as i32;
        let room = if row < WEAR { 7 } else { 14 };
        let shown = kinds.min(room);
        let mut all: Vec<u8> = (0..shown).map(|n| (looks[row] as i32 + n - shown / 2).rem_euclid(kinds) as u8).collect();
        if kinds <= room {
            all.sort_unstable();
        }
        all
    }

    /// `stamp` is the time now, for the backups' names
    pub fn key(&mut self, key: Key, stamp: &str) -> Option<Outcome> {
        self.changed = true;
        if self.modal.is_some() {
            return match key {
                Key::A => self.act(self.focus, stamp),
                Key::B => self.act(Do::Close, stamp),
                Key::Left | Key::Right => {
                    self.walk(key);
                    None
                }
                _ => None,
            };
        }
        match &self.page {
            Page::Home => match key {
                Key::Y => return self.act(Do::News, stamp),
                Key::Plus => return self.act(Do::Leave, stamp),
                Key::L | Key::R => {
                    self.modes.turn(false, key == Key::R);
                    return None;
                }
                Key::Left | Key::Right if self.focus == Do::Power => {
                    self.modes.turn(false, key == Key::Right);
                    return None;
                }
                Key::B => {
                    self.focus = Do::Play;
                    return None;
                }
                _ => {}
            },
            Page::Backups(_) => match (key, self.focus) {
                (Key::X, Do::Backup(n)) => return self.act(Do::Discard(n), stamp),
                (Key::B, _) => return self.act(Do::Close, stamp),
                _ => {}
            },
            Page::Looks { .. } => return self.key_looks(key, stamp),
            Page::Making(making) if making.step == 3 => return self.key_looks(key, stamp),
            Page::Making(_) => return self.key_making(key, stamp),
            Page::Ways if key == Key::B => return self.act(Do::Close, stamp),
            Page::Ways => {}
        }
        match key {
            Key::A => {
                let focus = self.focus;
                match (focus, self.buttons().iter().find(|button| button.does == focus)) {
                    (_, Some(button)) if !button.on => None,
                    // the card that's already picked
                    (Do::Pick(n), _) if n == self.picked => self.act(Do::Play, stamp),
                    _ => self.act(focus, stamp),
                }
            }
            Key::Up | Key::Down | Key::Left | Key::Right => {
                self.walk(key);
                None
            }
            _ => None,
        }
    }

    /// the looks being changed and the row it's at, a resident's or somebody's who's yet to be
    fn dressing(&mut self) -> Option<(&mut Choice, &mut usize)> {
        match &mut self.page {
            Page::Looks { looks, row, .. } => Some((looks, row)),
            Page::Making(making) if making.step == 3 => Some((&mut making.looks, &mut making.row)),
            _ => None,
        }
    }

    fn key_looks(&mut self, key: Key, stamp: &str) -> Option<Outcome> {
        let (save, leave) = if matches!(self.page, Page::Making(_)) { (Do::Next, Do::Back) } else { (Do::Save, Do::Undress) };
        let focus = self.focus;
        let here = matches!(focus, Do::Row(_));
        let (_, row) = self.dressing()?;
        let rows = Self::tab(*row);
        match key {
            Key::X => return self.act(save, stamp),
            Key::B => return self.act(leave, stamp),
            // on a row it's done w/ the looks
            Key::A => return self.act(if here { save } else { focus }, stamp),
            Key::L | Key::R => return self.act(Do::Tab(key == Key::R), stamp),
            Key::Left | Key::Right if here => {
                let does = Do::Turn(*row, key == Key::Right);
                return self.act(does, stamp);
            }
            Key::Left => self.focus = leave,
            Key::Right => self.focus = save,
            Key::Up => {
                *row = if here { row.saturating_sub(1).max(rows.start) } else { rows.end - 1 };
                self.focus = Do::Row(*row);
            }
            Key::Down if here && *row + 1 < rows.end => {
                *row += 1;
                self.focus = Do::Row(*row);
            }
            Key::Down if here => self.focus = save,
            Key::ZL | Key::ZR => {
                let Page::Looks { resident, looks, .. } = &mut self.page else { return None };
                let who = &self.profiles[self.picked].residents;
                let now = who.iter().position(|one| one.index == *resident).unwrap_or(0);
                if who.len() > 1 {
                    if choice(&who[now]) != *looks {
                        self.say("Salve ou cancele as mudanças antes de trocar de morador.");
                        return None;
                    }
                    let next = &who[(now + if key == Key::ZR { 1 } else { who.len() - 1 }) % who.len()];
                    (*resident, *looks) = (next.index, choice(next));
                }
            }
            _ => {}
        }
        None
    }

    fn key_making(&mut self, key: Key, stamp: &str) -> Option<Outcome> {
        let Page::Making(making) = &mut self.page else { return None };
        let step = making.step;
        match (step, key) {
            (_, Key::X) => return self.act(Do::Next, stamp),
            (_, Key::B) => return self.act(Do::Back, stamp),
            (2, Key::Left | Key::Right) if matches!(self.focus, Do::Row(_)) => {
                let Do::Row(n) = self.focus else { return None };
                return self.act(Do::Turn(n, key == Key::Right), stamp);
            }
            (2, Key::A) if matches!(self.focus, Do::Row(_)) => self.focus = Do::Next,
            (4, Key::Left | Key::L | Key::Right | Key::R) => return self.act(Do::Another(matches!(key, Key::Right | Key::R)), stamp),
            (5, Key::Left | Key::Right | Key::Up | Key::Down) => {
                let way = match key { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                if let Some(drawn) = making.maps.get_mut(making.at) {
                    drawn.tent = drawn.map.step(drawn.tent, way);
                }
            }
            (6, Key::Y) => return self.act(Do::Draw, stamp),
            (6, Key::L | Key::ZL | Key::R | Key::ZR) => return self.act(Do::Species(matches!(key, Key::R | Key::ZR)), stamp),
            // on, not to the closest, which is the way back
            (0..=2, Key::Down) if matches!(self.focus, Do::Write | Do::Row(1)) => self.focus = Do::Next,
            (4 | 5 | 7, Key::Up | Key::Down | Key::Left | Key::Right) => {}
            (_, Key::Up | Key::Down | Key::Left | Key::Right) => self.walk(key),
            (_, Key::A) => {
                let focus = self.focus;
                return self.act(focus, stamp);
            }
            _ => {}
        }
        None
    }

    /// what the keyboard gave, none when it was closed
    pub fn typed(&mut self, text: Option<String>) {
        self.changed = true;
        let (Page::Making(making), Some(text)) = (&mut self.page, text) else { return };
        let fine = fit(&text);
        if fine.is_empty() {
            return self.say("Use letras, números ou espaços, até 8.");
        }
        *(if making.step == 0 { &mut making.name } else { &mut making.town }) = fine;
        self.focus = Do::Next;
    }

    /// has another map drawn; whether there is one
    fn another(&mut self) -> bool {
        let (Page::Making(making), Some((kit, draw))) = (&mut self.page, &mut self.maker) else { return false };
        // (a map w/o room for the tent hasn't been seen, but asking again costs nothing)
        let mut error = String::new();
        for _ in 0..4 {
            let (slot, seed) = (stir(&mut self.luck) % 4, stir(&mut self.luck));
            match draw(slot, seed).and_then(|bytes| Drawn::new(bytes, kit)) {
                Ok(drawn) => {
                    making.maps.push(drawn);
                    making.at = making.maps.len() - 1;
                    return true;
                }
                Err(what) => error = what,
            }
        }
        self.say(tf("Não consegui sortear um mapa: {0}.", &[&known(error)]));
        false
    }

    /// what the making's own buttons do, none if it isn't one of those
    fn act_making(&mut self, does: Do, stamp: &str) -> bool {
        let species = self.maker.as_ref().map_or(0, |(kit, _)| Making::species(kit).len());
        let Page::Making(making) = &mut self.page else { return false };
        match does {
            Do::Row(_) if making.step == 2 => {}
            Do::Turn(n, up) if making.step == 2 => {
                making.turn(n == 1, up);
                self.flash = Some((n, up, FLASH));
            }
            Do::Another(true) => {
                self.focus = Do::Next;
                self.flash = Some((0, true, FLASH));
                if making.at + 1 < making.maps.len() {
                    making.at += 1;
                } else {
                    self.another();
                }
            }
            Do::Another(false) => {
                self.focus = Do::Next;
                if making.at > 0 {
                    making.at -= 1;
                    self.flash = Some((0, false, FLASH));
                }
            }
            Do::Species(up) => {
                making.species = (making.species + if up { 1 } else { species - 1 }) % species;
                self.flash = Some((0, up, FLASH));
                self.focus = self.first_friend();
            }
            Do::Friend(who) => {
                if let Some(at) = making.friends.iter().position(|&one| one == who) {
                    making.part(at);
                } else if making.friends.len() < VILLAGERS {
                    making.friends.push(who);
                } else {
                    self.say("A cidade começa com cinco vizinhos. Tire um deles para pôr outro.");
                }
            }
            Do::Draw => {
                let Some((kit, _)) = &self.maker else { return true };
                let some = making.draw(kit, &mut self.luck);
                // what the outline was on may be somebody else's now
                if matches!(self.focus, Do::Seat(_)) || self.focus == Do::Draw {
                    self.focus = Do::Draw;
                }
                if !some {
                    self.say("Você já escolheu os cinco vizinhos. Tire um deles para sortear outro no lugar.");
                }
            }
            Do::Seat(n) => {
                making.part(n);
                self.focus = if making.friends.is_empty() { self.first_friend() } else { Do::Seat(n.min(making.friends.len() - 1)) };
            }
            Do::Back if making.step > 0 => {
                making.step -= 1;
                self.settle_focus();
            }
            Do::Back if making.name.is_empty() => self.home(Do::Play),
            Do::Back => self.ask("Sair do assistente? O que você montou será perdido.", Do::Back),
            Do::Next => {
                let step = making.step;
                if step == 0 && making.name.is_empty() || step == 1 && making.town.is_empty() {
                    self.focus = Do::Write;
                    self.say(if step == 0 { "Escreva primeiro o seu nome." } else { "Escreva primeiro o nome da cidade." });
                } else if step + 1 == STEPS.len() {
                    self.found(stamp);
                } else if step != 3 || !making.maps.is_empty() || self.another() {
                    if let Page::Making(making) = &mut self.page {
                        making.step += 1;
                    }
                    self.settle_focus();
                }
            }
            _ => return false,
        }
        true
    }

    fn first_friend(&self) -> Do {
        let (Page::Making(making), Some((kit, _))) = (&self.page, &self.maker) else { return Do::Next };
        making.listed(kit).first().map_or(Do::Next, |&who| Do::Friend(who))
    }

    /// the outline to where a step begins
    fn settle_focus(&mut self) {
        let Page::Making(making) = &self.page else { return };
        self.focus = match making.step {
            0 if making.name.is_empty() => Do::Write,
            1 if making.town.is_empty() => Do::Write,
            2 => Do::Row(0),
            3 => Do::Row(making.row),
            6 => self.first_friend(),
            _ => Do::Next,
        };
    }

    /// the town into its profile
    fn found(&mut self, stamp: &str) {
        let (Page::Making(making), Some((kit, _))) = (&self.page, &self.maker) else { return };
        let done = making.save(kit, stamp, &mut self.luck).and_then(|save| self.shelf.found(making.into.as_ref(), &save, kit.friends(), kit.format(), stamp));
        match done {
            Ok(number) => {
                let town = making.town.clone();
                self.home(Do::Play);
                self.picked = self.profiles.iter().position(|profile| profile.number == number).unwrap_or(0);
                self.first = (self.picked + 2).saturating_sub(CARDS);
                self.say(tf("{0} está pronta! Aperte Jogar: você já chega como prefeito, com o cartão de cidadão e a barraca montada.", &[&town]));
            }
            Err(error) => self.say(tf("A cidade não foi criada: {0}.", &[&known(error)])),
        }
    }

    fn most_scroll(&self) -> f32 {
        let Page::Backups(list) = &self.page else { return 0.0 };
        (list.len() as i32 * EACH - LIST[3]).max(0) as f32
    }

    /// has that row of the backups in sight
    fn reveal(&mut self, n: usize) {
        let top = (n as i32 * EACH) as f32;
        self.scroll.1 = self.scroll.1.min(top).max(top + (EACH - LIST[3]) as f32).clamp(0.0, self.most_scroll());
    }

    /// a finger that moved up or down by that many pixels
    pub fn drag(&mut self, down: i32) {
        let Page::Backups(list) = &self.page else { return };
        if self.modal.is_some() {
            return;
        }
        let count = list.len();
        let to = (self.scroll.1 - down as f32).clamp(0.0, self.most_scroll());
        (self.scroll, self.changed) = ((to, to), true);
        // the outline stays where it can be seen
        if let Do::Backup(n) = self.focus {
            let (least, most) = ((to / EACH as f32).ceil() as usize, ((to as i32 + LIST[3]) / EACH - 1).max(0) as usize);
            self.focus = Do::Backup(n.clamp(least, most.max(least)).min(count - 1));
        }
    }

    /// the outline to the closest button that way
    fn walk(&mut self, key: Key) {
        // the lists go on past what's shown
        let (at, count) = match (&self.page, self.focus) {
            _ if self.modal.is_some() => (0, 0),
            (Page::Home, Do::Pick(n)) => (n, self.profiles.len() + 1),
            (Page::Home, Do::New) => (self.profiles.len(), self.profiles.len() + 1),
            (Page::Backups(list), Do::Backup(n)) => (n, list.len()),
            (Page::Backups(list), Do::Close) if key == Key::Up => (list.len(), list.len() + 1),
            _ => (0, 0),
        };
        if count > 0 && (key == Key::Up && at > 0 || key == Key::Down && at + 1 < count) {
            let to = if key == Key::Up { at - 1 } else { at + 1 };
            if matches!(self.page, Page::Backups(_)) {
                self.focus = Do::Backup(to);
                return self.reveal(to);
            }
            self.first = self.first.min(to).max((to + 1).saturating_sub(CARDS));
            self.focus = Do::New;
            if to < self.profiles.len() {
                (self.picked, self.focus) = (to, Do::Pick(to));
            }
            return;
        }
        // (the rows may still be on their way, where they are says nothing)
        if let (None, Page::Backups(_), Do::Backup(_)) = (&self.modal, &self.page, self.focus) {
            if key == Key::Down {
                self.focus = Do::Close;
            }
            return;
        }
        let all = self.buttons();
        let middle = |[left, top, width, height]: Rect| (left + width / 2, top + height / 2);
        let from = all.iter().find(|button| button.does == self.focus).map_or((640, 360), |button| middle(button.rect));
        let best = all
            .iter()
            // (X does that on the row itself)
            .filter(|button| button.on && button.does != self.focus && !matches!(button.does, Do::Discard(_) | Do::Species(_) | Do::Turn(..)))
            .filter_map(|button| {
                let to = middle(button.rect);
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let (along, across) = match key {
                    Key::Left => (-dx, dy),
                    Key::Right => (dx, dy),
                    Key::Up => (-dy, dx),
                    _ => (dy, dx),
                };
                (along > 20).then_some((along + across.abs() * 2, button.does))
            })
            .min_by_key(|&(far, _)| far);
        if let Some((_, does)) = best {
            // to the cards: the one that's picked
            self.focus = match does {
                Do::Pick(_) | Do::New if (self.first..self.first + CARDS).contains(&self.picked) && key == Key::Left => Do::Pick(self.picked),
                does => does,
            };
        }
    }

    pub fn tap(&mut self, at: (i32, i32), stamp: &str) -> Option<Outcome> {
        if let (None, Page::Making(making)) = (&self.modal, &mut self.page) {
            if making.step == 5 && inside(MAP, at) {
                self.changed = true;
                making.put(at);
                return None;
            }
        }
        let listed = |does: Do| matches!(does, Do::Backup(_) | Do::Discard(_));
        let does = self.buttons().into_iter().find(|button| button.on && inside(button.rect, at) && (!listed(button.does) || inside(LIST, at)))?.does;
        self.changed = true;
        self.focus = match does {
            Do::Turn(row, _) | Do::Try(row, _) => Do::Row(row),
            Do::Discard(n) => Do::Backup(n),
            does => does,
        };
        self.act(does, stamp)
    }

    fn act(&mut self, does: Do, stamp: &str) -> Option<Outcome> {
        if self.modal.is_none() && self.act_making(does, stamp) {
            return None;
        }
        match does {
            Do::Tongue => words::speak(words::now() + 1),
            Do::Power => self.modes.handheld = (self.modes.handheld + 1) % MODES.len(),
            Do::Write => {
                let Page::Making(making) = &self.page else { return None };
                return Some(if making.step == 0 { Outcome::Type(t("Seu nome, até 8 letras"), making.name.clone()) } else { Outcome::Type(t("Nome da cidade, até 8 letras"), making.town.clone()) });
            }
            Do::Tab(clothes) => {
                let (_, row) = self.dressing()?;
                if (*row >= WEAR) != clothes {
                    *row = if clothes { WEAR } else { 0 };
                }
                self.focus = Do::Row(*row);
            }
            Do::Guided => {
                let into = matches!(self.page, Page::Home).then(|| self.profile().clone());
                self.page = Page::Making(Box::new(Making::new(into, &mut self.luck)));
                self.settle_focus();
            }
            // (the making's own, seen to above)
            Do::Next | Do::Back | Do::Another(_) | Do::Species(_) | Do::Friend(_) | Do::Seat(_) | Do::Draw => {}
            Do::New if self.maker.is_some() && !matches!(self.page, Page::Ways) => (self.page, self.focus) = (Page::Ways, Do::Guided),
            Do::Pick(n) => (self.picked, self.focus) = (n, Do::Play),
            Do::New | Do::Scratch => match self.shelf.create() {
                Ok(number) => {
                    self.home(Do::Play);
                    self.picked = self.profiles.iter().position(|profile| profile.number == Some(number)).unwrap_or(0);
                    self.first = (self.picked + 2).saturating_sub(CARDS);
                    self.say("Perfil criado. O jogo começa do zero nele: aperte Jogar para conhecer o Rover e criar sua cidade. O visual pode ser mudado aqui depois que você salvar no jogo.");
                }
                Err(error) => self.say(error),
            },
            Do::Play => {
                if let Some(trouble) = &self.profile().trouble {
                    let text = tf("O save deste perfil está com problema: {0}. Restaure um backup antes de jogar.", &[&known(trouble.to_string())]);
                    self.say(text);
                    return None;
                }
                return Some(Outcome::Play(self.profile().clone()));
            }
            Do::Dress => {
                if let Some(resident) = self.profile().residents.first() {
                    let (resident, looks) = (resident.index, choice(resident));
                    (self.page, self.focus) = (Page::Looks { resident, looks, row: 0 }, Do::Row(0));
                }
            }
            Do::Row(n) => {
                if let Some((_, row)) = self.dressing() {
                    *row = n;
                }
            }
            Do::Turn(n, _) if matches!(self.page, Page::Looks { looks, .. } if looks[n] == OWN) => {
                self.act(Do::Row(n), stamp);
                self.say("Esta peça não é uma das iniciais, e trocá-la aqui faria você perdê-la. Para mudar por aqui, vista antes no jogo uma das roupas com que se começa.");
            }
            Do::Turn(n, up) => {
                if let Some((looks, row)) = self.dressing() {
                    (*row, looks[n]) = (n, (looks[n] + if up { 1 } else { KINDS[n] - 1 }) % KINDS[n]);
                    self.flash = Some((n, up, FLASH));
                }
            }
            Do::Try(n, value) => {
                if let Some((looks, _)) = self.dressing() {
                    looks[n] = value;
                }
            }
            Do::Undress if self.unsaved() => self.ask("Sair sem salvar o visual novo? As mudanças serão perdidas.", Do::Undress),
            Do::Undress => self.home(Do::Dress),
            Do::Save => {
                if !self.unsaved() {
                    self.home(Do::Play);
                } else if let Page::Looks { resident, looks, .. } = self.page {
                    let (looks, woman, clothes) = split(looks);
                    match self.shelf.dress(&self.profile().clone(), resident, looks, woman, clothes, stamp) {
                        Ok(()) => {
                            self.home(Do::Play);
                            self.say("Visual salvo. O save de antes ficou guardado nos backups.");
                        }
                        Err(error) => self.say(tf("Nada foi mudado: {0}.", &[&known(error)])),
                    }
                }
            }
            Do::Keep => match self.shelf.back_up(self.profile(), stamp, "manual") {
                Ok(_) => self.say("Backup feito e conferido."),
                Err(error) => self.say(tf("O backup não foi feito: {0}.", &[&known(error)])),
            },
            Do::Restore => {
                let list = self.shelf.backups();
                if list.is_empty() {
                    self.say("Ainda não há backups.");
                } else {
                    (self.page, self.focus, self.scroll) = (Page::Backups(list), Do::Backup(0), (0.0, 0.0));
                }
            }
            Do::Backup(n) => {
                let Page::Backups(list) = &self.page else { return None };
                self.chosen = list.get(n).cloned();
                let (when, _) = told(&self.chosen.as_ref()?.name);
                let who = self.profile().number.unwrap_or(1);
                let now = if self.profile().played() { t("O save atual dele vai para os backups antes.") } else { "" };
                self.ask(format!("{} {now}", tf("Colocar o backup de {0} no Perfil {1}?", &[&when, &who])).trim_end(), Do::Restore);
            }
            Do::Discard(n) => {
                let Page::Backups(list) = &self.page else { return None };
                self.chosen = list.get(n).cloned();
                let (when, _) = told(&self.chosen.as_ref()?.name);
                let who = self.chosen.as_ref()?.residents.first().map_or(String::new(), |one| format!(" ({}, {})", one.name, one.town));
                self.ask(tf("Apagar o backup de {0}? Ele some do cartão e não dá para desfazer.", &[&format!("{when}{who}")]), Do::Discard(n));
            }
            Do::Remove => {
                let who = self.profile().number.unwrap_or(1);
                let kept = if self.profile().played() { t("O save dele vai para os backups e pode ser restaurado depois.") } else { "" };
                self.ask(format!("{} {kept}", tf("Apagar o Perfil {0}?", &[&who])).trim_end(), Do::Remove);
            }
            Do::Yes => return self.agreed(stamp),
            Do::News => {
                self.say("Procurando uma versão nova...");
                return Some(Outcome::Look);
            }
            Do::Close => match self.modal.take() {
                Some(modal) => self.focus = modal.back,
                None if matches!(self.page, Page::Ways) => self.home(Do::New),
                None => self.home(Do::Restore),
            },
            Do::Leave => return Some(Outcome::Leave),
        }
        None
    }

    fn agreed(&mut self, stamp: &str) -> Option<Outcome> {
        let modal = self.modal.take()?;
        let profile = self.profile().clone();
        match (modal.yes?, self.chosen.take()) {
            (Do::Undress, _) => self.home(Do::Dress),
            (Do::Back, _) => self.home(Do::Play),
            (Do::Discard(n), Some(backup)) => {
                let done = self.shelf.discard(&backup);
                let list = self.shelf.backups();
                if list.is_empty() {
                    self.home(Do::Restore);
                } else {
                    let next = n.min(list.len() - 1);
                    (self.page, self.focus) = (Page::Backups(list), Do::Backup(next));
                    self.reveal(next);
                }
                if let Err(error) = done {
                    self.say(tf("O backup não foi apagado: {0}.", &[&known(error)]));
                }
            }
            (yes, chosen) => {
                let (done, said) = match (yes, chosen) {
                    (Do::Restore, Some(backup)) => (self.shelf.restore(&profile, &backup, stamp), "Backup restaurado."),
                    (Do::Remove, _) => (self.shelf.remove(&profile, stamp), "Perfil apagado."),
                    _ => return None,
                };
                if yes == Do::Remove {
                    (self.picked, self.first) = (0, 0);
                }
                self.home(Do::Play);
                match done {
                    Ok(()) => self.say(said),
                    Err(error) => self.say(tf("Não deu certo: {0}.", &[&known(error)])),
                }
            }
        }
        None
    }

    fn who(profile: &Profile) -> (String, String) {
        match (&profile.trouble, profile.residents.first()) {
            (Some(_), _) => (t("Save com problema").into(), t("Restaure um backup").into()),
            (_, Some(one)) => {
                let more = profile.residents.len() - 1;
                (one.name.clone(), if more > 0 { tf("{0}, mais {1} morador(es)", &[&one.town, &more]) } else { one.town.clone() })
            }
            _ => (t("Jogo novo").into(), t("Cidade ainda não criada").into()),
        }
    }

    fn portrait(&mut self, canvas: &mut Canvas, looks: Option<(Looks, bool, Clothes)>, part: Part, rect: Rect, radius: i32) {
        match looks.and_then(|(looks, woman, clothes)| self.portraits.as_mut()?.picture(looks, woman, clothes, part)) {
            Some((pixels, side)) => canvas.picture(&pixels, (side as i32, side as i32), rect, radius),
            None => {
                canvas.fill(rect, radius, 0xBFD8A8, 255);
                canvas.text("?", rect[0] + rect[2] / 2, rect[1] + rect[3] / 2, rect[3] as u32 / 2, CREAM, Side::Middle);
            }
        }
    }

    /// where the pad is: a thick orange line w/ white inside it, which shows on green too
    fn outline(canvas: &mut Canvas, [left, top, width, height]: Rect, radius: i32) {
        canvas.fill([left - 7, top - 7, width + 14, height + 14], radius + 7, ORANGE, 255);
        canvas.fill([left - 3, top - 3, width + 6, height + 6], radius + 3, 0xFFFFFF, 255);
    }

    /// and an arrow beside what fills a row
    fn pointer(canvas: &mut Canvas, [left, top, _, height]: Rect) {
        canvas.arrow(left - 30, top + height / 2, 15, ORANGE);
    }

    pub fn draw(&mut self, canvas: &mut Canvas) {
        canvas.check(0xF9DFA2, 0xFBE6B4);
        // under something said the pad isn't here
        let focus = self.modal.is_none().then_some(self.focus);
        match &self.page {
            Page::Home => self.draw_home(canvas, focus),
            Page::Backups(_) => self.draw_backups(canvas, focus),
            Page::Looks { .. } => self.draw_looks(canvas, focus),
            Page::Ways => self.draw_ways(canvas, focus),
            Page::Making(_) => self.draw_making(canvas, focus),
        }
        for button in self.page_buttons().iter().filter(|button| !button.label.is_empty() && !matches!(button.does, Do::Discard(_))) {
            self.draw_button(canvas, button, focus);
        }
        if let Some(modal) = &self.modal {
            canvas.fill([0, 0, 1280, 720], 0, 0x2A1E14, 130);
            canvas.framed([300, 166, 680, 400], 30, CREAM, 0xE9C98A, 6);
            let lines = canvas.lines(&modal.text, 28, 600);
            for (n, line) in lines.iter().enumerate() {
                canvas.text(line, 640, 316 - (lines.len() as i32 - 1) * 19 + n as i32 * 38, 28, DARK, Side::Middle);
            }
            for button in &Self::modal_buttons(modal) {
                self.draw_button(canvas, button, Some(self.focus));
            }
        }
        self.draw_guide(canvas);
        if matches!(self.page, Page::Home) {
            self.draw_power(canvas, focus == Some(Do::Power));
        }
    }

    fn draw_guide(&self, canvas: &mut Canvas) {
        canvas.fill([0, 676, 1280, 44], 0, CREAM, 235);
        canvas.fill([0, 675, 1280, 2], 0, EDGE, 255);
        let guide: Vec<(&str, &str)> = self.guide().into_iter().map(|(key, what)| (t(key), t(what))).collect();
        let wide = |canvas: &Canvas, key: &str| (canvas.length(key, 19) + 18).max(30);
        let whole: i32 = guide.iter().map(|(key, what)| wide(canvas, key) + 10 + canvas.length(what, 21)).sum::<i32>() + (guide.len() as i32 - 1) * 44;
        let mut x = 1232 - whole;
        for (key, what) in guide {
            let size = wide(canvas, key);
            canvas.fill([x, 683, size, 30], 15, DARK, 255);
            canvas.text(key, x + size / 2, 698, 19, CREAM, Side::Middle);
            canvas.text(what, x + size + 10, 698, 21, DARK, Side::Left);
            x += size + 10 + canvas.length(what, 21) + 44;
        }
    }

    /// the way the game is drawn in handheld mode, and on the dock. The one in use now is green
    fn draw_power(&self, canvas: &mut Canvas, lit: bool) {
        if lit {
            Self::outline(canvas, POWER, 15);
            canvas.fill(POWER, 15, WARM, 255);
        }
        let mode = self.modes.mode();
        let [mut x, top, _, height] = POWER;
        let y = top + height / 2;
        canvas.fill([x + 4, top, 50, height], 15, DARK, 255);
        canvas.text("L/R", x + 29, y, 19, CREAM, Side::Middle);
        x += 66;
        let colour = |on: bool| if on { GREEN } else { DARK };
        for (text, ink, after) in [
            (t("Portátil:"), SOFT, 7),
            (t(mode.name), colour(!self.docked), 7),
            (&format!("({}x, {} MHz)", mode.scale, mode.mhz), SOFT, 30),
            (t("Na base:"), SOFT, 7),
            (&format!("1080p, {}x", self.modes.dock), colour(self.docked), 0),
        ] {
            canvas.text(text, x, y, 20, ink, Side::Left);
            x += canvas.length(text, 20) + after;
        }
    }

    /// what stays up while the game loads
    pub fn draw_loading(&mut self, canvas: &mut Canvas) {
        canvas.check(0xF9DFA2, 0xFBE6B4);
        let profile = self.profile().clone();
        let looks = profile.residents.first().map(|one| (one.looks, one.woman, one.clothes));
        canvas.fill([490, 170, 300, 300], 40, CREAM, 255);
        self.portrait(canvas, looks, Part::Bust, [500, 180, 280, 280], 32);
        let (name, town) = Self::who(&profile);
        canvas.text(&format!("{name}, {town}"), 640, 520, 32, DARK, Side::Middle);
        canvas.text(t("Abrindo o jogo..."), 640, 572, 26, GREEN, Side::Middle);
    }

    fn draw_button(&self, canvas: &mut Canvas, button: &Button, focus: Option<Do>) {
        let lit = focus == Some(button.does);
        let pushed = match (button.does, self.flash) {
            (Do::Turn(row, up), Some((at, way, _))) => (row, up) == (at, way),
            (Do::Another(up) | Do::Species(up), Some((_, way, _))) => up == way,
            _ => false,
        };
        let green = matches!(button.does, Do::Play | Do::Save | Do::Yes | Do::Next);
        // a tab that's open
        let open = match (&self.page, button.does) {
            (Page::Looks { row, .. }, Do::Tab(clothes)) => (*row >= WEAR) == clothes,
            (Page::Making(making), Do::Tab(clothes)) => (making.row >= WEAR) == clothes,
            _ => false,
        };
        let (fill, ink) = match button.does {
            _ if !button.on => (0xE6DCC6, 0xA89A83),
            _ if pushed => (ORANGE, 0xFFFFFF),
            _ if open => (DARK, CREAM),
            _ if green => (if lit { 0x2F8A4D } else { GREEN }, 0xFFFFFF),
            Do::Remove => (if lit { WARM } else { CREAM }, RED),
            _ => (if lit { WARM } else { CREAM }, DARK),
        };
        if lit {
            Self::outline(canvas, button.rect, 18);
            canvas.fill(button.rect, 18, fill, 255);
        } else {
            canvas.framed(button.rect, 18, fill, if pushed { ORANGE } else { EDGE }, 3);
        }
        let [left, top, width, height] = button.rect;
        let size = if matches!(button.does, Do::Play) { 36 } else if matches!(button.does, Do::Turn(..) | Do::Species(_)) { 40 } else { 26 };
        canvas.text(&button.label, left + width / 2, top + height / 2, size, ink, Side::Middle);
        if lit && green {
            // green on a screen across the room: the arrow says it again
            canvas.arrow(left + 22, top + height / 2, 12, 0xFFFFFF);
        }
        if lit && button.does == Do::New {
            Self::pointer(canvas, button.rect);
        }
    }

    fn draw_home(&mut self, canvas: &mut Canvas, focus: Option<Do>) {
        canvas.text("FallenLeaf", 48, 54, 38, DARK, Side::Left);
        canvas.text(&format!("v{}", self.version), 580, 58, 23, FAINT, Side::Left);
        let shown: Vec<(usize, Profile)> = self.profiles.iter().cloned().enumerate().skip(self.first).take(CARDS).collect();
        for (n, profile) in shown {
            let rect = [48, 116 + (n - self.first) as i32 * 134, 470, 116];
            let lit = focus == Some(Do::Pick(n));
            if lit {
                Self::outline(canvas, [rect[0] - 4, rect[1] - 4, rect[2] + 8, rect[3] + 8], 26);
                Self::pointer(canvas, [rect[0] - 2, rect[1], rect[2], rect[3]]);
            }
            let picked = n == self.picked;
            canvas.framed(rect, 22, if lit { WARM } else if picked { 0xFFFFFF } else { CREAM }, if picked { GREEN } else { EDGE }, if picked { 5 } else { 3 });
            let looks = profile.residents.first().map(|one| (one.looks, one.woman, one.clothes));
            self.portrait(canvas, looks, Part::Bust, [rect[0] + 10, rect[1] + 10, 96, 96], 18);
            let (name, town) = Self::who(&profile);
            canvas.text(&tf("Perfil {0}", &[&profile.number.unwrap_or(1)]), rect[0] + 126, rect[1] + 26, 19, SOFT, Side::Left);
            if picked {
                canvas.fill([rect[0] + 338, rect[1] + 12, 118, 28], 14, GREEN, 255);
                canvas.text(t("Selecionado"), rect[0] + 397, rect[1] + 26, 17, 0xFFFFFF, Side::Middle);
            }
            canvas.text(&canvas.fitted(&name, 30, 320), rect[0] + 126, rect[1] + 57, 30, DARK, Side::Left);
            let town = canvas.fitted(&town, 22, 290);
            canvas.text(&town, rect[0] + 126, rect[1] + 90, 22, GREEN, Side::Left);
            if let Some(one) = profile.residents.first() {
                canvas.sign(one.woman, rect[0] + 126 + canvas.length(&town, 22) + 20, rect[1] + 90, 24, SIGNS[one.woman as usize]);
            }
        }
        if self.first + CARDS < self.profiles.len() + 1 {
            canvas.text("▼", 283, 660, 20, FAINT, Side::Middle);
        }
        canvas.framed([560, 106, 680, 304], 28, CREAM, EDGE, 3);
        let profile = self.profile().clone();
        let looks = profile.residents.first().map(|one| (one.looks, one.woman, one.clothes));
        // smaller when the villagers go under it
        let faces: Vec<(&str, &[u8])> = self.maker.as_ref().map_or(Vec::new(), |(kit, _)| profile.villagers.iter().filter_map(|&id| kit.face(id)).collect());
        let (side, x) = if faces.is_empty() { (268, 876) } else { (160, 762) };
        let wide = 1226 - x;
        let rows: [i32; 6] = if faces.is_empty() { [170, 220, 268, 304, 340, 376] } else { [142, 184, 222, 248, 274, 222] };
        self.portrait(canvas, looks, Part::Bust, [578, 124, side, side], 24);
        let (name, town) = Self::who(&profile);
        canvas.text(&canvas.fitted(&name, 42, wide), x, rows[0], 42, DARK, Side::Left);
        // beside the town: a man or a woman, the word too where there's room
        let town = canvas.fitted(&town, 28, wide - 50);
        canvas.text(&town, x, rows[1], 28, GREEN, Side::Left);
        if let Some(one) = profile.residents.first() {
            let (word, colour, at) = (t(if one.woman { "Feminino" } else { "Masculino" }), SIGNS[one.woman as usize], x + canvas.length(&town, 28) + 26);
            canvas.sign(one.woman, at, rows[1], 30, colour);
            if at + 20 + canvas.length(word, 24) <= 1226 {
                canvas.text(word, at + 20, rows[1], 24, colour, Side::Left);
            }
        }
        let size = if faces.is_empty() { 23 } else { 21 };
        if let Some(one) = profile.residents.first().filter(|one| one.birthday.0 > 0) {
            canvas.text(&tf("Aniversário: {0}", &[&short(one.birthday)]), x, rows[2], size, SOFT, Side::Left);
            canvas.text(&tf("Bells: {0}", &[&grouped(one.bells)]), x, rows[3], size, SOFT, Side::Left);
            canvas.text(&tf("Tempo de jogo: {0}", &[&spent(one.played)]), x, rows[4], size, SOFT, Side::Left);
        }
        let others: Vec<String> = profile.residents.iter().skip(1).map(|one| one.name.clone()).collect();
        if !others.is_empty() {
            // (beside the birthday when there's no line left for it)
            let from = if faces.is_empty() { x } else { x + 220 };
            canvas.text(&canvas.fitted(&tf("Com {0}", &[&others.join(", ")]), 21, 1226 - from), from, rows[5], 21, SOFT, Side::Left);
        }
        // five large ones, or two rows w/ the names beside them
        let few = faces.len() <= 5;
        for (n, (name, photo)) in faces.into_iter().enumerate() {
            let left = 578 + n as i32 % 5 * 130;
            if few {
                canvas.picture(photo, (64, 64), [left + 26, 298, 72, 72], 16);
                canvas.text(&canvas.fitted(name, 19, 124), left + 62, 387, 19, DARK, Side::Middle);
            } else {
                let top = 298 + n as i32 / 5 * 53;
                canvas.picture(photo, (64, 64), [left, top, 47, 47], 12);
                canvas.text(&canvas.fitted(name, 17, 78), left + 52, top + 23, 17, DARK, Side::Left);
            }
        }
    }

    fn draw_backups(&self, canvas: &mut Canvas, focus: Option<Do>) {
        let Page::Backups(list) = &self.page else { return };
        canvas.text(t("Restaurar backup"), 140, 58, 40, DARK, Side::Left);
        let at = match self.modal.as_ref().map_or(self.focus, |modal| modal.back) {
            Do::Backup(n) => tf("{0} de {1}", &[&(n + 1), &list.len()]),
            _ => tf("{0} no total", &[&list.len()]),
        };
        canvas.text(&at, 1140, 62, 26, FAINT, Side::Right);
        canvas.clip = (LIST[1] - 8, LIST[1] + LIST[3] + 2);
        for (n, backup) in list.iter().enumerate() {
            let rect = self.row_rect(n);
            if rect[1] + rect[3] + 8 < canvas.clip.0 || rect[1] - 8 > canvas.clip.1 {
                continue;
            }
            let lit = focus == Some(Do::Backup(n));
            if lit {
                Self::outline(canvas, rect, 16);
                Self::pointer(canvas, rect);
                canvas.fill(rect, 16, WARM, 255);
            } else {
                canvas.framed(rect, 16, CREAM, EDGE, 3);
            }
            let (when, why) = told(&backup.name);
            let y = rect[1] + 35;
            canvas.text(&when, 164, y, 25, DARK, Side::Left);
            let who = backup.residents.first().map_or(t("sem cidade").to_owned(), |one| format!("{}, {}", one.name, one.town));
            canvas.text(&canvas.fitted(&who, 25, 230), 458, y, 25, GREEN, Side::Left);
            canvas.text(&canvas.fitted(&why, 20, 280), 986, y, 20, SOFT, Side::Right);
            let out = [rect[0] + rect[2] - 110, rect[1] + 14, 92, 42];
            canvas.framed(out, 14, CREAM, 0xE3BFB4, 2);
            canvas.text(t("Apagar"), out[0] + 46, y, 20, RED, Side::Middle);
        }
        canvas.clip = (0, 720);
        let most = self.most_scroll();
        if most > 0.0 {
            let [_, top, _, height] = LIST;
            let size = height * height / (list.len() as i32 * EACH);
            canvas.fill([1130, top, 10, height], 5, 0xE3C98F, 255);
            canvas.fill([1130, top + ((height - size) as f32 * self.scroll.0 / most) as i32, 10, size], 5, DARK, 255);
        }
    }

    fn draw_looks(&mut self, canvas: &mut Canvas, focus: Option<Do>) {
        let unsaved = self.unsaved();
        let Page::Looks { resident, looks, row } = self.page else { return };
        let Some(one) = self.profile().residents.iter().find(|one| one.index == resident).cloned() else { return };
        canvas.text(&tf("Visual de {0}", &[&one.name]), 48, 54, 38, DARK, Side::Left);
        canvas.framed([48, 114, 460, 460], 36, CREAM, EDGE, 6);
        self.portrait(canvas, Some(split(looks)), if row < WEAR { Part::Bust } else { Part::Whole }, [48, 114, 460, 460], 36);
        if unsaved {
            canvas.framed([168, 602, 220, 44], 22, 0xFFF4D6, 0xE0A63C, 2);
            canvas.text(t("Ainda não salvo"), 278, 624, 23, 0x8A5200, Side::Middle);
        } else {
            canvas.text(t("Como está no jogo"), 278, 624, 23, FAINT, Side::Middle);
        }
        self.draw_features(canvas, focus, looks, row);
    }

    fn draw_features(&mut self, canvas: &mut Canvas, focus: Option<Do>, looks: Choice, row: usize) {
        for n in Self::tab(row) {
            let (name, rect) = (t(FEATURES[n]), Self::feature_rect(n));
            if focus == Some(Do::Row(n)) {
                Self::outline(canvas, rect, 14);
                Self::pointer(canvas, rect);
                canvas.fill(rect, 14, WARM, 255);
            } else {
                canvas.fill(rect, 14, if n == row { 0xFFFFFF } else { CREAM }, if n == row { 255 } else { 200 });
            }
            let middle = rect[1] + ROWS.2 / 2;
            canvas.text(name, 584, middle, 25, DARK, Side::Left);
            if n == 0 {
                canvas.text(t(if looks[0] == 1 { "Feminino" } else { "Masculino" }), 906, middle, 23, SIGNS[looks[0] as usize & 1], Side::Right);
                for (sex, x) in [(0u8, 1036), (1, 1126)] {
                    let has = looks[0] == sex;
                    if has {
                        canvas.fill([x - 34, rect[1] + 2, 68, ROWS.2 - 4], 16, SIGNS[sex as usize], 255);
                    }
                    canvas.sign(sex == 1, x, middle, 26, if has { 0xFFFFFF } else { 0xB5A48C });
                }
                continue;
            }
            match looks[n] {
                OWN => canvas.text(t("do jogo"), 1081, middle, 22, FAINT, Side::Middle),
                has => canvas.text(&tf("{0} de {1}", &[&(has + 1), &KINDS[n]]), 1081, middle, 23, 0x2F7D48, Side::Middle),
            }
        }
        for (n, value) in Self::near(row, looks).into_iter().enumerate() {
            let rect = Self::piece_rect(row, n);
            let mut other = looks;
            other[row] = value;
            // which one it has now, the pad is on the row
            canvas.framed(rect, 16, CREAM, if value == looks[row] { GREEN } else { EDGE }, if value == looks[row] { 5 } else { 2 });
            self.portrait(canvas, Some(split(other)), match row { ..WEAR => Part::Bust, WEAR => Part::Top, _ => Part::Feet }, rect, 16);
            if row == 0 {
                canvas.fill([rect[0] + 56, rect[1] + 56, 30, 30], 15, SIGNS[value as usize & 1], 255);
                canvas.sign(value == 1, rect[0] + 71, rect[1] + 71, 22, 0xFFFFFF);
            }
        }
    }

    fn draw_ways(&mut self, canvas: &mut Canvas, focus: Option<Do>) {
        canvas.text(t("Como começar?"), 140, 100, 40, DARK, Side::Left);
        let ways = [
            (Do::Guided, 180, "Montar minha cidade agora", "Nome, aniversário, visual, mapa, barraca e vizinhos, tudo escolhido aqui. O jogo já abre na cidade, com o cartão de cidadão."),
            (Do::Scratch, 370, "Começar do jeito do jogo", "A viagem de trem com o Rover e todas as conversas do primeiro dia."),
        ];
        for (does, y, title, about) in ways {
            let rect = [140, y, 1000, 150];
            if focus == Some(does) {
                Self::outline(canvas, rect, 24);
                Self::pointer(canvas, rect);
                canvas.fill(rect, 24, WARM, 255);
            } else {
                canvas.framed(rect, 24, CREAM, EDGE, 3);
            }
            canvas.text(t(title), 176, y + 40, 32, DARK, Side::Left);
            for (n, line) in canvas.lines(t(about), 23, 920).iter().enumerate() {
                canvas.text(line, 176, y + 84 + n as i32 * 32, 23, SOFT, Side::Left);
            }
        }
    }

    /// a map w/ what's on it, and the tent where it's to be
    fn draw_map(canvas: &mut Canvas, drawn: &Drawn, [left, top, width, height]: Rect, tent: bool, spots: bool) {
        canvas.framed([left, top, width, height], 20, CREAM, EDGE, 5);
        canvas.picture(&drawn.picture.0, drawn.picture.1, [left, top, width, height], 20);
        let at = |x: i32, y: i32| (left + (x * 2 + 1) * width / 160, top + (y * 2 + 1) * height / 128);
        if spots {
            let cell = width / 80;
            for (x, y) in drawn.map.places() {
                canvas.fill([left + x as i32 * cell, top + y as i32 * cell, cell, cell], 0, 0xFFF3A0, 110);
            }
        }
        for (mark, x, y, turned) in drawn.map.marks() {
            let ((x, y), (right, down)) = (at(x, y), mark.off());
            // (the title's map has a bit more all around, where the crossing and the dock stick out to)
            let y = (y + down * ICON).clamp(top + 7 * ICON + 3, top + height - 7 * ICON);
            canvas.stamp(mark.icon(drawn.icons), (x + right * ICON, y), ICON, turned);
        }
        if tent {
            let (x, y) = at(drawn.tent.0 as i32, drawn.tent.1 as i32);
            Self::draw_tent(canvas, drawn.icons, x, y);
        }
    }

    /// the title has the tent as the player's house from the start
    fn draw_tent(canvas: &mut Canvas, icons: &[u8], x: i32, y: i32) {
        canvas.framed([x - 28, y - 28, 56, 56], 28, 0xFFFFFF, ORANGE, 4);
        canvas.stamp(Mark::Own.icon(icons), (x + 1, y - 2), ICON, 0);
    }

    fn draw_making(&mut self, canvas: &mut Canvas, focus: Option<Do>) {
        let Page::Making(making) = std::mem::replace(&mut self.page, Page::Ways) else { return };
        self.draw_step(canvas, focus, &making);
        self.page = Page::Making(making);
    }

    fn draw_step(&mut self, canvas: &mut Canvas, focus: Option<Do>, making: &Making) {
        let step = making.step;
        canvas.text(t(STEPS[step]), 48, 54, 38, DARK, Side::Left);
        for n in 0..STEPS.len() {
            let x = 1220 - (STEPS.len() - 1 - n) as i32 * 34;
            canvas.fill([x - 10, 44, 20, 20], 10, if n < step { GREEN } else if n == step { ORANGE } else { 0xE3C98F }, 255);
        }
        canvas.text(&tf("Passo {0} de {1}", &[&(step + 1), &STEPS.len()]), 960, 54, 22, FAINT, Side::Right);
        let row = |canvas: &mut Canvas, rect: Rect, lit: bool, picked: bool| {
            if lit {
                Self::outline(canvas, rect, 16);
                canvas.fill(rect, 16, WARM, 255);
            } else {
                canvas.framed(rect, 16, if picked { 0xFFFFFF } else { CREAM }, if picked { GREEN } else { EDGE }, if picked { 5 } else { 3 });
            }
        };
        match step {
            0 | 1 => {
                let (text, ask, more) = if step == 0 { (&making.name, "Como você se chama?", "Até 8 letras. Os vizinhos vão chamar você assim. Não dá para mudar depois.") } else { (&making.town, "Como se chama a sua cidade?", "Até 8 letras. Não dá para mudar depois.") };
                canvas.text(t(ask), 640, 220, 34, DARK, Side::Middle);
                let rect = [340, 300, 600, 96];
                row(canvas, rect, focus == Some(Do::Write), false);
                if text.is_empty() {
                    canvas.text(t("Toque aqui ou aperte A"), 640, 348, 28, SOFT, Side::Middle);
                } else {
                    canvas.text(text, 640, 348, 42, DARK, Side::Middle);
                }
                canvas.text(t(more), 640, 450, 24, FAINT, Side::Middle);
            }
            2 => {
                canvas.text(t("Quando é o seu aniversário?"), 640, 180, 34, DARK, Side::Middle);
                for (n, (name, value)) in [("Dia", making.birthday.0.to_string()), ("Mês", t(NAMES[making.birthday.1 as usize - 1]).to_owned())].into_iter().enumerate() {
                    let rect = [300, 250 + n as i32 * 110, 690, 84];
                    row(canvas, rect, focus == Some(Do::Row(n)), false);
                    if focus == Some(Do::Row(n)) {
                        Self::pointer(canvas, rect);
                    }
                    canvas.text(t(name), 340, rect[1] + 42, 30, DARK, Side::Left);
                    canvas.text(&value, 835, rect[1] + 42, if n == 0 { 36 } else { 25 }, 0x2F7D48, Side::Middle);
                }
                canvas.text(t("No dia, os vizinhos fazem festa."), 640, 510, 24, FAINT, Side::Middle);
            }
            3 => {
                canvas.framed([48, 114, 460, 460], 36, CREAM, EDGE, 6);
                self.portrait(canvas, Some(split(making.looks)), if making.row < WEAR { Part::Bust } else { Part::Whole }, [48, 114, 460, 460], 36);
                canvas.text(t("Dá para mudar depois, aqui no menu"), 278, 612, 20, FAINT, Side::Middle);
                self.draw_features(canvas, focus, making.looks, making.row);
            }
            4 | 5 => {
                let Some(drawn) = making.maps.get(making.at) else { return };
                Self::draw_map(canvas, drawn, MAP, step == 5, step == 5);
                if step == 4 {
                    canvas.text(&tf("Mapa {0} de {1} já sorteados", &[&(making.at + 1), &making.maps.len()]), 730, 140, 26, DARK, Side::Left);
                    canvas.text(t("Os anteriores ficam guardados."), 730, 176, 21, FAINT, Side::Left);
                } else {
                    for (n, line) in canvas.lines(t("Mova a barraca pelos lugares claros, onde ela cabe. Depois ela vira a sua casa e não muda de lugar."), 24, 500).iter().enumerate() {
                        canvas.text(line, 730, 140 + n as i32 * 34, 24, DARK, Side::Left);
                    }
                }
                let marks = [(Mark::Hall, "Prefeitura"), (Mark::Plaza, "Praça"), (Mark::Shop, "Re-Tail"), (Mark::Station, "Estação"), (Mark::House, "Casas dos vizinhos"), (Mark::Bridge, "Ponte"), (Mark::Dock, "Cais"), (Mark::Own, "Sua barraca")];
                for (n, (mark, name)) in marks.into_iter().enumerate().take(if step == 5 { 8 } else { 7 }) {
                    let (x, y) = (752 + n as i32 / 4 * 220, 330 + n as i32 % 4 * 60);
                    if mark == Mark::Own {
                        Self::draw_tent(canvas, drawn.icons, x, y);
                    } else {
                        canvas.stamp(mark.icon(drawn.icons), (x, y), ICON, 0);
                    }
                    canvas.text(t(name), x + 40, y, 23, DARK, Side::Left);
                }
            }
            6 => {
                let Some((kit, _)) = &self.maker else { return };
                for n in 0..VILLAGERS {
                    let rect = Self::seat_rect(n);
                    match making.friends.get(n).map(|&who| &kit.villagers[who]) {
                        Some(one) => {
                            row(canvas, rect, focus == Some(Do::Seat(n)), true);
                            canvas.picture(kit.photo(making.friends[n]), (64, 64), [rect[0] + 10, rect[1] + 8, 64, 64], 12);
                            canvas.text(one.name, rect[0] + 90, rect[1] + 28, 27, DARK, Side::Left);
                            canvas.text(&format!("{}, {}", capital(t(one.species)), t(one.manner()).to_lowercase()), rect[0] + 90, rect[1] + 59, 19, SOFT, Side::Left);
                            if making.drawn.contains(&making.friends[n]) {
                                canvas.text(t("sorteado"), rect[0] + rect[2] - 18, rect[1] + 26, 17, 0x2F7D48, Side::Right);
                            }
                        }
                        None => {
                            canvas.fill(rect, 16, CREAM, 150);
                            canvas.text(t("Por sorteio"), rect[0] + 24, rect[1] + 40, 24, FAINT, Side::Left);
                        }
                    }
                }
                let species = Making::species(kit);
                canvas.framed([576, 104, 578, 60], 18, CREAM, EDGE, 3);
                canvas.text(&capital(t(species[making.species])), 865, 134, 30, DARK, Side::Middle);
                canvas.text(&tf("{0} de {1}", &[&(making.species + 1), &species.len()]), 1134, 134, 19, SOFT, Side::Right);
                for (n, who) in making.listed(kit).into_iter().enumerate() {
                    let rect = [490 + (n % 4) as i32 * 190, 180 + (n / 4) as i32 * 66, 180, 56];
                    let one = &kit.villagers[who];
                    let picked = making.friends.contains(&who);
                    row(canvas, rect, focus == Some(Do::Friend(who)), picked);
                    if picked {
                        canvas.fill([rect[0] + 160, rect[1] + 36, 13, 13], 6, GREEN, 255);
                    }
                    canvas.picture(kit.photo(who), (64, 64), [rect[0] + 5, rect[1] + 5, 46, 46], 11);
                    canvas.text(&canvas.fitted(one.name, 21, 118), rect[0] + 58, rect[1] + 19, 21, DARK, Side::Left);
                    canvas.text(t(one.manner()), rect[0] + 58, rect[1] + 42, 16, SOFT, Side::Left);
                }
            }
            _ => {
                let Some(drawn) = making.maps.get(making.at) else { return };
                canvas.framed([48, 114, 300, 300], 30, CREAM, EDGE, 5);
                self.portrait(canvas, Some(split(making.looks)), Part::Whole, [48, 114, 300, 300], 30);
                let woman = making.looks[0] == 1;
                canvas.text(&making.name, 376, 146, 38, DARK, Side::Left);
                canvas.sign(woman, 392 + canvas.length(&making.name, 38), 146, 32, SIGNS[woman as usize]);
                canvas.text(&making.town, 376, 194, 28, GREEN, Side::Left);
                canvas.text(t("Aniversário:"), 376, 242, 22, SOFT, Side::Left);
                canvas.text(&long(making.birthday), 376, 272, 24, DARK, Side::Left);
                let Some((kit, _)) = &self.maker else { return };
                canvas.text(t("Vizinhos"), 48, 456, 26, DARK, Side::Left);
                for (n, &who) in making.friends.iter().enumerate() {
                    canvas.picture(kit.photo(who), (64, 64), [180 + n as i32 * 74, 424, 64, 64], 12);
                }
                let names: Vec<&str> = making.friends.iter().map(|&who| kit.villagers[who].name).collect();
                let left = VILLAGERS - names.len();
                let said = match (names.is_empty(), left) {
                    (true, _) => t("Os cinco por sorteio, como no jogo.").to_owned(),
                    (_, 0) => format!("{}.", names.join(", ")),
                    _ => tf("{0} e mais {1} por sorteio.", &[&names.join(", "), &left]),
                };
                for (n, line) in canvas.lines(&said, 23, 540).iter().enumerate() {
                    canvas.text(line, 48, 516 + n as i32 * 32, 23, SOFT, Side::Left);
                }
                Self::draw_map(canvas, drawn, [680, 114, 560, 448], true, false);
            }
        }
    }
}

/// a birthday, day and month
fn short((day, month): (u8, u8)) -> String {
    if words::english() { long((day, month)) } else { format!("{day:02}/{month:02}") }
}

fn long((day, month): (u8, u8)) -> String {
    let name = t(NAMES[(month as usize).clamp(1, 12) - 1]);
    if words::english() { format!("{name} {day}") } else { format!("{day} de {}", name.to_lowercase()) }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// 1234567 as 1.234.567
fn grouped(number: u32) -> String {
    let digits = number.to_string();
    digits.chars().enumerate().flat_map(|(n, digit)| (n > 0 && (digits.len() - n) % 3 == 0).then_some(if words::english() { ',' } else { '.' }).into_iter().chain([digit])).collect()
}

fn spent(seconds: u32) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => t("menos de 1 min").into(),
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes:02} min"),
    }
}

/// the newest release's number from what GitHub answers, and whether it's newer than ours
pub fn newer(answer: &str, ours: &str) -> Result<(String, bool), String> {
    let field = |name: &str| -> Option<String> {
        let from = answer.find(&format!("\"{name}\""))? + name.len() + 2;
        let rest = answer[from..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
        Some(rest[..rest.find('"')?].to_owned())
    };
    let tag = field("tag_name").ok_or_else(|| match field("message") {
        Some(message) if message == "Not Found" => t("o repositório não existe ou ainda não tem versões publicadas").to_owned(),
        Some(message) => tf("o GitHub respondeu: {0}", &[&message]),
        None => t("não entendi a resposta do GitHub").to_owned(),
    })?;
    let number = numbers(&tag).ok_or_else(|| tf("a versão \"{0}\" não tem número", &[&tag]))?;
    let newest = Some(number) > numbers(ours);
    Ok((tag, newest))
}

/// what's between the points of a version, "v0.1" and "0.1" and "0.1.0" being the same one
fn numbers(version: &str) -> Option<[u32; 3]> {
    let text = version.trim_start_matches(|c: char| !c.is_ascii_digit());
    let text = &text[..text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len())];
    let mut out = [0; 3];
    text.split('.').next().filter(|first| !first.is_empty())?;
    for (at, part) in text.split('.').filter(|part| !part.is_empty()).take(3).enumerate() {
        out[at] = part.parse().ok()?;
    }
    Some(out)
}

/// `owner/name`, and nothing else that could end up in an address
pub fn repository(text: &str) -> Option<&str> {
    let text = text.trim().trim_start_matches("https://github.com/").trim_end_matches('/');
    let (owner, name) = text.split_once('/')?;
    let fine = |part: &str| !part.is_empty() && part != "." && part != ".." && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (fine(owner) && fine(name)).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// whether all that's on the buttons and at the foot has the room it needs
    fn fits(menu: &Launcher, canvas: &Canvas) {
        let tongue = words::TONGUES[words::now()].1;
        for one in menu.buttons() {
            let size = if matches!(one.does, Do::Play) { 36 } else if matches!(one.does, Do::Turn(..) | Do::Species(_)) { 40 } else { 26 };
            assert!(canvas.length(&one.label, size) <= one.rect[2] - 14, "{tongue}: {} em {:?}", one.label, one.rect);
        }
        let guide = menu.guide();
        let whole: i32 = guide.iter().map(|(key, what)| (canvas.length(t(key), 19) + 18).max(30) + 10 + canvas.length(t(what), 21)).sum::<i32>() + (guide.len() as i32 - 1) * 44;
        let from = if matches!(menu.page, Page::Home) { POWER[0] + POWER[2] + 10 } else { 40 };
        assert!(1232 - whole >= from, "{tongue}: rodape com {whole}");
        for mode in MODES {
            let said = [t("Portátil:"), t(mode.name), "(3x, 460 MHz)", t("Na base:"), "1080p, 4x"].iter().map(|text| canvas.length(text, 20)).sum::<i32>();
            assert!(66 + said + 51 <= POWER[2], "{tongue}: perfil com {said}");
        }
    }

    /// the same page in the other languages
    fn others(menu: &mut Launcher, canvas: &mut Canvas, out: &str, name: &str) {
        fits(menu, canvas);
        for tongue in 1..words::TONGUES.len() {
            words::speak(tongue);
            fits(menu, canvas);
            crate::canvas::SAID.take();
            menu.draw(canvas);
            // nothing's left in Portuguese (what's asked over a page was said b4), or off the page
            for (text, from, to) in crate::canvas::SAID.take() {
                assert!(from >= 0 && to <= 1280, "{name}: {text} vai de {from} a {to}");
                assert!(menu.modal.is_some() || words::WORDS.iter().all(|row| row[0] != text || row[tongue] == text || row[1..].contains(&text.as_str())), "{name}: sem traducao: {text}");
            }
            std::fs::write(format!("{out}/{name}-{}.rgba", words::TONGUES[tongue].0), &canvas.pixels).unwrap();
        }
        words::speak(0);
        menu.draw(canvas);
    }

    #[test]
    fn dates_go_the_languages_way() {
        assert_eq!((short((5, 3)), long((5, 3))), ("05/03".into(), "5 de março".into()));
        words::speak(1);
        assert_eq!((short((5, 3)), told("2026-12-27_12-05-33_perfil2_manual").0, grouped(1234567)), ("March 5".into(), "2026-12-27 at 12:05".into(), "1,234,567".into()));
        words::speak(2);
        assert_eq!((long((5, 3)), told("2026-12-27_12-05-33_perfil2_manual").1), ("5 de marzo".into(), "Perfil 2, hecho por ti".into()));
    }

    #[test]
    fn releases_are_compared_by_number() {
        assert_eq!(newer(r#"{"url":"x","tag_name": "v0.2","name":"y"}"#, "0.1"), Ok(("v0.2".into(), true)));
        assert_eq!(newer(r#"{"tag_name":"v0.10"}"#, "0.9.4"), Ok(("v0.10".into(), true)));
        assert_eq!(newer(r#"{"tag_name":"1.0-beta"}"#, "0.9"), Ok(("1.0-beta".into(), true)));
        assert_eq!(newer(r#"{"tag_name":"v0.1.0"}"#, "0.1"), Ok(("v0.1.0".into(), false)));
        assert_eq!(newer(r#"{"tag_name":"v0.1"}"#, "0.1"), Ok(("v0.1".into(), false)));
        assert!(newer(r#"{"message":"Not Found"}"#, "0.1").unwrap_err().contains("não existe"));
        assert!(newer("<html>", "0.1").is_err() && newer(r#"{"tag_name":"beta"}"#, "0.1").is_err());
        assert_eq!(repository(" https://github.com/a-b/c.d/\n"), Some("a-b/c.d"));
        assert!(repository("a").is_none() && repository("a/b/c").is_none() && repository("a/b?x").is_none() && repository("../x").is_none());
    }

    #[test]
    fn backups_are_told_by_date() {
        assert_eq!(told("2026-12-27_12-05-33_perfil2_antes-do-visual-2"), ("27/12/2026 às 12:05".into(), "Perfil 2, antes de mudar o visual".into()));
        assert_eq!(told("outra coisa").0, "outra coisa");
    }

    #[test]
    fn numbers_and_times_are_said() {
        assert_eq!((grouped(0), grouped(999), grouped(1000), grouped(1234567)), ("0".into(), "999".into(), "1.000".into(), "1.234.567".into()));
        assert_eq!((spent(20), spent(483), spent(3600 * 3 + 300)), ("menos de 1 min".into(), "8 min".into(), "3 h 05 min".into()));
        assert_eq!(capital("águia"), "Águia");
    }

    /// the home page w/ the villagers of a save, and w/ all ten houses full
    #[test]
    fn the_villagers_are_on_the_home_page() {
        let (Ok(save), Ok(font), Ok(out)) = (std::env::var("SAVE"), std::env::var("FONT"), std::env::var("OUT")) else { return };
        let root = std::env::temp_dir().join(format!("acnl-vizinhos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let place = root.join("user/savedata/0004000000086300");
        std::fs::create_dir_all(&place).unwrap();
        std::fs::copy(save, place.join("garden_plus.dat")).unwrap();
        let mut canvas = Canvas::new(Box::leak(std::fs::read(font).unwrap().into_boxed_slice())).unwrap();
        let portraits = Portraits::new(include_bytes!("looks.bin"), include_bytes!("wear.bin")).unwrap();
        let kit = Kit::new(include_bytes!("town.bin")).unwrap();
        let mut menu = Launcher::new(Shelf::new(&root), Some(portraits), "0.1", None, Some((kit, Box::new(|_, _| Err(String::new())))), 9);
        assert_eq!(menu.profiles[0].villagers.len(), 5);
        menu.draw(&mut canvas);
        std::fs::write(format!("{out}/n1-vizinhos.rgba"), &canvas.pixels).unwrap();
        let second = Resident { name: "Beatriz".into(), index: 1, ..menu.profiles[0].residents[0].clone() };
        menu.profiles[0].residents.push(second);
        (menu.profiles[0].residents[0].bells, menu.profiles[0].residents[0].name) = (999_999_999, "WWWWWWWW".into());
        menu.profiles[0].villagers = vec![143, 398, 347, 360, 377, 303, 95, 218, 270, 0];
        menu.changed = true;
        menu.draw(&mut canvas);
        std::fs::write(format!("{out}/n2-dez.rgba"), &canvas.pixels).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// the three ways of handheld mode, by the pad, and what's said of the dock
    #[test]
    fn the_way_its_drawn_is_picked() {
        let (Ok(save), Ok(font), Ok(out)) = (std::env::var("SAVE"), std::env::var("FONT"), std::env::var("OUT")) else { return };
        let root = std::env::temp_dir().join(format!("acnl-modos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let place = root.join("user/savedata/0004000000086300");
        std::fs::create_dir_all(&place).unwrap();
        std::fs::copy(save, place.join("garden_plus.dat")).unwrap();
        let mut canvas = Canvas::new(Box::leak(std::fs::read(font).unwrap().into_boxed_slice())).unwrap();
        let portraits = Portraits::new(include_bytes!("looks.bin"), include_bytes!("wear.bin")).unwrap();
        let kit = Kit::new(include_bytes!("town.bin")).unwrap();
        let mut menu = Launcher::new(Shelf::new(&root), Some(portraits), "0.1", None, Some((kit, Box::new(|_, _| Err(String::new())))), 9);
        let mut shoot = |menu: &mut Launcher, name: &str| {
            menu.draw(&mut canvas);
            std::fs::write(format!("{out}/{name}.rgba"), &canvas.pixels).unwrap();
            others(menu, &mut canvas, &out, name);
        };
        assert_eq!(menu.modes.mode().key, "maximo");
        shoot(&mut menu, "p1-maximo");
        // what the game puts up for a while, for the bench: its size, then its pixels
        let mut plain = Canvas::new(Box::leak(std::fs::read(std::env::var("FONT").unwrap()).unwrap().into_boxed_slice())).unwrap();
        for (name, docked) in [("portatil", false), ("base", true)] {
            let (pixels, wide, tall) = plain.plate(&menu.modes.told(docked, 1080));
            assert_eq!(pixels.len(), (wide * tall * 4) as usize);
            assert!(pixels[3] == 0 && pixels.chunks(4).all(|p| p[..3].iter().all(|&c| c <= p[3])));
            std::fs::write(format!("{out}/aviso-{name}.bin"), [&(wide as u32).to_le_bytes()[..], &(tall as u32).to_le_bytes()[..], &pixels[..]].concat()).unwrap();
        }
        assert!(menu.key(Key::L, "").is_none() && menu.modes.mode().key == "equilibrado");
        shoot(&mut menu, "p2-equilibrado");
        // down to it from the big buttons, then a side at a time, and A goes around
        for _ in 0..6 { if menu.focus != Do::Power { menu.key(Key::Down, ""); } }
        assert_eq!(menu.focus, Do::Power);
        menu.key(Key::Left, "");
        assert_eq!(menu.modes.mode().key, "economico");
        shoot(&mut menu, "p3-economico");
        menu.key(Key::Left, "");
        assert_eq!((menu.modes.mode().key, menu.focus), ("economico", Do::Power));
        for want in ["equilibrado", "maximo", "economico"] { menu.key(Key::A, ""); assert_eq!(menu.modes.mode().key, want); }
        menu.tap((200, 698), "");
        assert_eq!(menu.modes.mode().key, "equilibrado");
        menu.key(Key::Up, "");
        assert!(menu.focus != Do::Power);
        menu.moved(true);
        assert!(menu.stale());
        shoot(&mut menu, "p4-base");
        // each press of the language's button is the next one, by the finger too
        menu.focus = Do::Tongue;
        for want in ["en", "es", "pt"] {
            if want == "es" { menu.tap((730, 50), "") } else { menu.key(Key::A, "") };
            assert_eq!(words::TONGUES[words::now()].0, want);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// a map w/ each of the four ways the bridge lies
    #[test]
    fn the_bridges_lie_across() {
        let (Ok(towns), Ok(font), Ok(out)) = (std::env::var("TOWNS"), std::env::var("FONT"), std::env::var("OUT")) else { return };
        let mut canvas = Canvas::new(Box::leak(std::fs::read(font).unwrap().into_boxed_slice())).unwrap();
        let kit = Kit::new(include_bytes!("town.bin")).unwrap();
        let all: Vec<Drawn> = (0..64).map(|n| Drawn::new(std::fs::read(format!("{towns}/{n}")).unwrap(), &kit).unwrap()).collect();
        for (n, turned) in [0, 45, 90, 135].into_iter().enumerate() {
            let drawn = all.iter().find(|one| one.map.marks().iter().any(|mark| mark.0 == Mark::Bridge && mark.3 == turned)).unwrap();
            Launcher::draw_map(&mut canvas, drawn, [n as i32 % 2 * 640, n as i32 / 2 * 360, 440, 352], false, false);
        }
        std::fs::write(format!("{out}/pontes.rgba"), &canvas.pixels).unwrap();
    }

    /// a town from the first step to its save, a picture of each
    #[test]
    fn a_town_is_made() {
        let (Ok(towns), Ok(font), Ok(out)) = (std::env::var("TOWNS"), std::env::var("FONT"), std::env::var("OUT")) else { return };
        let root = std::env::temp_dir().join(format!("acnl-cidade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut canvas = Canvas::new(Box::leak(std::fs::read(font).unwrap().into_boxed_slice())).unwrap();
        let portraits = Portraits::new(include_bytes!("looks.bin"), include_bytes!("wear.bin")).unwrap();
        let kit = Kit::new(include_bytes!("town.bin")).unwrap();
        let mut asked = 0;
        let draw: Draw = Box::new(move |_, _| { asked += 1; if asked == 3 { return Err("teste".into()) } std::fs::read(format!("{towns}/{}", asked % 64)).map_err(|error| error.to_string()) });
        let mut menu = Launcher::new(Shelf::new(&root), Some(portraits), "0.1", None, Some((kit, draw)), 9);
        let mut shoot = |menu: &mut Launcher, name: &str| {
            let start = std::time::Instant::now();
            menu.draw(&mut canvas);
            println!("{name}: {:?}", start.elapsed());
            std::fs::write(format!("{out}/{name}.rgba"), &canvas.pixels).unwrap();
            others(menu, &mut canvas, &out, name);
        };
        let now = "2026-06-15_12-20-00";
        fn making(menu: &Launcher) -> &Making { let Page::Making(making) = &menu.page else { panic!() }; making }
        shoot(&mut menu, "m0-perfil-vazio");
        // out right away, nothing to lose
        menu.focus = Do::Dress;
        menu.focus = Do::Guided;
        for key in [Key::A, Key::B] { menu.key(key, now); }
        assert!(matches!(menu.page, Page::Home) && menu.modal.is_none());
        menu.focus = Do::New;
        menu.key(Key::A, now);
        shoot(&mut menu, "m1-como-comecar");
        menu.key(Key::Down, now);
        assert_eq!(menu.focus, Do::Scratch);
        menu.key(Key::B, now);
        assert!(matches!(menu.page, Page::Home) && menu.focus == Do::New);
        for key in [Key::A, Key::A] { menu.key(key, now); }
        // the name: nothing goes on w/o one
        shoot(&mut menu, "m2-nome");
        menu.key(Key::X, now);
        assert!(menu.modal.is_some());
        menu.key(Key::A, now);
        assert_eq!(menu.key(Key::A, now), Some(Outcome::Type("Seu nome, até 8 letras", String::new())));
        menu.typed(None);
        assert!(menu.modal.is_none() && making(&menu).name.is_empty());
        menu.typed(Some("日本".into()));
        assert!(menu.modal.is_some());
        menu.key(Key::A, now);
        menu.typed(Some(" Vinícius Neves".into()));
        assert_eq!((making(&menu).name.as_str(), menu.focus), ("Vinícius", Do::Next));
        // leaving asks from now on
        menu.key(Key::B, now);
        assert!(menu.modal.is_some());
        for key in [Key::A, Key::A] { menu.key(key, now); }
        assert!(matches!(menu.key(Key::A, now), Some(Outcome::Type(_, _))));
        menu.typed(Some("Aurora".into()));
        shoot(&mut menu, "m3-cidade");
        menu.key(Key::A, now);
        assert_eq!((making(&menu).step, menu.focus), (2, Do::Row(0)));
        // from the first of January back to the 31st, then to February
        for key in [Key::Left, Key::Down, Key::Right] { menu.key(key, now); }
        assert_eq!(making(&menu).birthday, (29, 2));
        shoot(&mut menu, "m4-aniversario");
        for key in [Key::Down, Key::A] { menu.key(key, now); }
        assert_eq!((making(&menu).step, menu.focus), (3, Do::Row(0)));
        let had = making(&menu).looks;
        menu.key(Key::Right, now);
        assert_eq!(making(&menu).looks[0], 1 - had[0]);
        shoot(&mut menu, "m5-personagem");
        for key in [Key::R, Key::Right] { menu.key(key, now); }
        assert_eq!(making(&menu).looks[WEAR], (had[WEAR] + 1) % KINDS[WEAR]);
        shoot(&mut menu, "m6-roupas");
        menu.key(Key::A, now);
        assert_eq!((making(&menu).step, making(&menu).maps.len()), (4, 1));
        // on, on (one fails and is asked again), back to the first and forward again w/o drawing
        for key in [Key::Right, Key::Right] { menu.key(key, now); }
        assert_eq!((making(&menu).at, making(&menu).maps.len()), (2, 3));
        for key in [Key::Left, Key::Left, Key::Left, Key::Right] { menu.key(key, now); }
        assert_eq!((making(&menu).at, making(&menu).maps.len()), (1, 3));
        shoot(&mut menu, "m7-mapa");
        menu.key(Key::A, now);
        let was = making(&menu).maps[1].tent;
        for key in [Key::Left, Key::Left, Key::Down] { menu.key(key, now); }
        let is = making(&menu).maps[1].tent;
        assert!(is != was && making(&menu).maps[1].map.spot(is.0, is.1));
        shoot(&mut menu, "m8-barraca");
        menu.tap((MAP[0] + 100, MAP[1] + 300), now);
        let put = making(&menu).maps[1].tent;
        assert!(making(&menu).maps[1].map.spot(put.0, put.1));
        menu.key(Key::X, now);
        // everybody fits on the page, each on their own place
        let kit = &menu.maker.as_ref().unwrap().0;
        let kinds = Making::species(kit).len();
        let mut all = 0;
        for n in 0..kinds {
            let Page::Making(making) = &mut menu.page else { panic!() };
            making.species = n;
            let listed = making.listed(&menu.maker.as_ref().unwrap().0).len();
            assert!((1..=24).contains(&listed), "{listed}");
            all += listed;
        }
        assert_eq!(all, 278);
        let Page::Making(there) = &mut menu.page else { panic!() };
        there.species = 0;
        for key in [Key::R, Key::A, Key::R, Key::Right, Key::A, Key::L, Key::A] { menu.key(key, now); }
        // (the last one taken back)
        assert_eq!(making(&menu).friends.len(), 1);
        for key in [Key::A, Key::R, Key::R, Key::A, Key::Right, Key::A, Key::R, Key::A] { menu.key(key, now); }
        assert_eq!(making(&menu).friends.len(), 5);
        menu.key(Key::R, now);
        menu.key(Key::A, now);
        assert!(menu.modal.is_some());
        menu.key(Key::A, now);
        // one out by its place on the left
        menu.tap((100, 240), now);
        assert!(making(&menu).friends.len() == 4 && menu.focus == Do::Seat(1));
        shoot(&mut menu, "m9-vizinhos");
        // a draw leaves the ones chosen, and each one after it brings somebody else to the same place
        let four = making(&menu).friends.clone();
        let mut fifth = Vec::new();
        for n in 0..6 {
            if n == 5 { menu.tap((250, 620), now) } else { menu.key(Key::Y, now) };
            assert!(menu.modal.is_none() && making(&menu).friends.len() == 5 && making(&menu).friends[..4] == four[..] && making(&menu).drawn == making(&menu).friends[4..]);
            fifth.push(making(&menu).friends[4]);
        }
        assert!(fifth.windows(2).all(|pair| pair[0] != pair[1]));
        shoot(&mut menu, "m9b-sorteado");
        // w/ nobody chosen all five are, again and again
        let kept = making(&menu).friends.clone();
        let Page::Making(there) = &mut menu.page else { panic!() };
        (there.friends, there.drawn) = (Vec::new(), Vec::new());
        menu.key(Key::Y, now);
        let one = making(&menu).friends.clone();
        shoot(&mut menu, "m9c-cinco");
        menu.key(Key::Y, now);
        assert!(one.len() == 5 && making(&menu).friends.len() == 5 && one.iter().all(|who| !making(&menu).friends.contains(who)));
        // and w/ all five chosen it says so and changes nothing
        let Page::Making(there) = &mut menu.page else { panic!() };
        (there.friends, there.drawn) = (kept.clone(), Vec::new());
        menu.key(Key::Y, now);
        assert!(menu.modal.is_some() && making(&menu).friends == kept);
        menu.key(Key::A, now);
        let Page::Making(there) = &mut menu.page else { panic!() };
        there.friends = four;
        menu.key(Key::X, now);
        shoot(&mut menu, "ma-conferir");
        // all the way back and forth, nothing is lost
        for _ in 0..7 { menu.key(Key::B, now); }
        assert!(menu.modal.is_none() && making(&menu).step == 0);
        for _ in 0..7 { menu.key(Key::X, now); }
        assert_eq!((making(&menu).step, making(&menu).maps.len(), making(&menu).at, making(&menu).maps[1].tent), (7, 3, 1, put));
        let (looks, friends) = (making(&menu).looks, making(&menu).friends.clone());
        let ids: Vec<u16> = friends.iter().map(|&n| menu.maker.as_ref().unwrap().0.villagers[n].id).collect();
        menu.key(Key::A, now);
        shoot(&mut menu, "mb-pronta");
        menu.key(Key::A, now);
        assert_eq!((menu.profiles.len(), menu.picked), (2, 1));
        let one = menu.profiles[1].residents[0].clone();
        assert_eq!((one.name.as_str(), one.town.as_str(), one.birthday, choice(&one)), ("Vinícius", "Aurora", (29, 2), looks));
        let save = std::fs::read(root.join("perfis/2/user/savedata/0004000000086300/garden_plus.dat")).unwrap();
        assert!(ids.iter().enumerate().all(|(n, id)| save[0x292D0 + 0x2518 * n..][..2] == id.to_le_bytes()));
        std::fs::write(format!("{out}/assistente.dat"), save).unwrap();
        shoot(&mut menu, "mc-inicio");
        assert_eq!(std::fs::read_dir(root.join("perfis/2/user")).unwrap().count(), 1);
        // the first profile, still empty, gets one too
        menu.focus = Do::Pick(1);
        menu.key(Key::Up, now);
        menu.focus = Do::Guided;
        menu.key(Key::A, now);
        menu.typed(Some("Ana".into()));
        menu.key(Key::X, now);
        menu.typed(Some("Lua".into()));
        for _ in 0..6 { menu.key(Key::X, now); }
        menu.key(Key::X, now);
        assert_eq!((menu.profiles.len(), menu.picked, menu.profiles[0].residents[0].name.as_str()), (2, 0, "Ana"));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// goes thru all of it on a copy of a save, a picture of each page
    #[test]
    fn a_walk_thru_the_menu() {
        let (Ok(save), Ok(font), Ok(out)) = (std::env::var("SAVE"), std::env::var("FONT"), std::env::var("OUT")) else { return };
        let root = std::env::temp_dir().join(format!("acnl-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("user/savedata/0004000000086300");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&save, dir.join("garden_plus.dat")).unwrap();
        let was = std::fs::read(&save).unwrap();
        let mut canvas = Canvas::new(Box::leak(std::fs::read(font).unwrap().into_boxed_slice())).unwrap();
        let portraits = Portraits::new(include_bytes!("looks.bin"), include_bytes!("wear.bin")).unwrap();
        let mut menu = Launcher::new(Shelf::new(&root), Some(portraits), "0.1", None, None, 1);
        let mut shoot = |menu: &mut Launcher, name: &str| {
            let start = std::time::Instant::now();
            menu.draw(&mut canvas);
            println!("{name}: {:?}", start.elapsed());
            std::fs::write(format!("{out}/{name}.rgba"), &canvas.pixels).unwrap();
            others(menu, &mut canvas, &out, name);
        };
        let now = "2026-12-27_12-00-00";
        let looks = |menu: &Launcher| match menu.page { Page::Looks { looks, .. } => looks, _ => panic!() };
        shoot(&mut menu, "1-inicio");
        // straight in w/ one press, out and to the news w/ one too
        let Some(Outcome::Play(first)) = menu.key(Key::A, now) else { panic!() };
        assert_eq!(first.number, None);
        assert_eq!(menu.key(Key::Plus, now), Some(Outcome::Leave));
        assert_eq!(menu.key(Key::Y, now), Some(Outcome::Look));
        menu.key(Key::B, now);
        assert!(menu.modal.is_none() && menu.focus == Do::Play);
        // everything on the first page can be reached
        let mut seen = vec![menu.focus];
        for _ in 0..12 {
            for key in [Key::Up, Key::Down, Key::Left, Key::Right] {
                for from in seen.clone() {
                    menu.focus = from;
                    menu.walk(key);
                    if !seen.contains(&menu.focus) { seen.push(menu.focus) }
                }
            }
        }
        for button in menu.buttons() { assert!(seen.contains(&button.does), "{:?}", button.does) }
        menu.focus = Do::Pick(0);
        shoot(&mut menu, "2-foco-no-perfil");
        // the looks by whole rows
        menu.focus = Do::Dress;
        menu.key(Key::A, now);
        assert_eq!(menu.focus, Do::Row(0));
        // man or woman, by the pad and by the signs
        assert_eq!(looks(&menu)[0], 0);
        menu.key(Key::Right, now);
        assert_eq!(looks(&menu)[0], 1);
        shoot(&mut menu, "c-feminino");
        menu.key(Key::Left, now);
        assert_eq!(looks(&menu)[0], 0);
        menu.tap((1126, 181), now);
        assert_eq!((looks(&menu)[0], menu.focus), (1, Do::Row(0)));
        menu.tap((1036, 181), now);
        assert!(!menu.unsaved());
        shoot(&mut menu, "d-masculino");
        menu.key(Key::Down, now);
        let own = looks(&menu);
        menu.key(Key::Right, now);
        menu.key(Key::Right, now);
        menu.key(Key::Left, now);
        assert_eq!(looks(&menu)[1], own[1] + 1);
        assert_eq!(menu.flash.map(|(row, up, _)| (row, up)), Some((1, false)));
        for _ in 0..FLASH { menu.stale(); }
        assert!(menu.flash.is_none());
        for _ in 0..4 { menu.key(Key::Down, now); }
        assert_eq!(menu.focus, Do::Row(5));
        for _ in 0..7 { menu.key(Key::Right, now); }
        shoot(&mut menu, "3-visual");
        // clothes, all of the starters and no other
        // (in their own tab, the body's last row leads out of it only to the buttons)
        menu.key(Key::Down, now);
        assert_eq!(menu.focus, Do::Save);
        menu.key(Key::Up, now);
        assert_eq!(menu.focus, Do::Row(5));
        for key in [Key::R, Key::R, Key::L, Key::L] { menu.key(key, now); }
        assert_eq!(menu.focus, Do::Row(0));
        menu.tap((1070, 126), now);
        assert_eq!(menu.focus, Do::Row(WEAR));
        for (n, name) in ["e-camiseta", "f-meias", "g-sapatos"].into_iter().enumerate() {
            if n > 0 { menu.key(Key::Down, now); }
            assert_eq!(menu.focus, Do::Row(WEAR + n));
            for _ in 0..KINDS[WEAR + n] { menu.key(Key::Right, now); }
            assert_eq!(looks(&menu)[WEAR + n], own[WEAR + n]);
            for _ in 0..=n { menu.key(Key::Left, now); }
            shoot(&mut menu, name);
        }
        let Page::Looks { looks: now_has, .. } = &mut menu.page else { panic!() };
        let kept = std::mem::replace(&mut now_has[WEAR], OWN);
        menu.focus = Do::Row(WEAR);
        menu.act(Do::Row(WEAR), now);
        shoot(&mut menu, "h-peca-do-jogo");
        menu.key(Key::Right, now);
        assert!(menu.modal.is_some() && looks(&menu)[WEAR] == OWN);
        menu.key(Key::B, now);
        let Page::Looks { looks: now_has, .. } = &mut menu.page else { panic!() };
        now_has[WEAR] = kept;
        for _ in 0..2 { menu.key(Key::Down, now); }
        menu.key(Key::Down, now);
        assert_eq!(menu.focus, Do::Save);
        shoot(&mut menu, "4-visual-salvar");
        menu.key(Key::Left, now);
        assert_eq!(menu.focus, Do::Undress);
        menu.key(Key::Up, now);
        assert_eq!(menu.focus, Do::Row(8));
        // a finger on an arrow and on a picture
        menu.key(Key::L, now);
        let before = looks(&menu);
        menu.tap((960, 229), now);
        assert_eq!((menu.focus, looks(&menu)[1]), (Do::Row(1), before[1] - 1));
        menu.tap((560 + 98 * 6 + 5, 500), now);
        assert_eq!(looks(&menu)[1], before[1] + 2);
        // leaving asks, no goes back to the same looks
        let changed = looks(&menu);
        menu.key(Key::B, now);
        assert_eq!(menu.focus, Do::Close);
        shoot(&mut menu, "5-sem-salvar");
        menu.key(Key::A, now);
        assert_eq!((looks(&menu), menu.focus), (changed, Do::Row(1)));
        for key in [Key::B, Key::Right, Key::A] { menu.key(key, now); }
        assert!(matches!(menu.page, Page::Home) && choice(&menu.profiles[0].residents[0]) == own);
        // unchanged it doesn't ask
        for key in [Key::A, Key::B] { menu.key(key, now); }
        assert!(matches!(menu.page, Page::Home) && menu.modal.is_none());
        // X saves from anywhere
        for key in [Key::A, Key::Right, Key::Down, Key::Right, Key::X] { menu.key(key, now); }
        shoot(&mut menu, "6-salvo");
        menu.key(Key::A, now);
        assert!(menu.profiles[0].residents[0].woman);
        assert_eq!(menu.profiles[0].residents[0].looks[0], own[1] + 1);
        // two more profiles, w/ the backup in the last
        for _ in 0..2 { menu.focus = Do::New; menu.key(Key::A, now); menu.key(Key::A, now); }
        assert_eq!((menu.profiles.len(), menu.picked), (3, 2));
        menu.focus = Do::Restore;
        menu.key(Key::A, now);
        // no is what's under A, and the list is still there
        menu.key(Key::A, now);
        shoot(&mut menu, "7-confirma");
        menu.key(Key::A, now);
        assert!(menu.profiles[2].residents.is_empty() && menu.focus == Do::Backup(0));
        for key in [Key::A, Key::Right, Key::A, Key::A] { menu.key(key, now); }
        assert_eq!(menu.profiles[2].residents, first.residents);
        assert_eq!(std::fs::read(menu.profiles[2].user().join("savedata/0004000000086300/garden_plus.dat")).unwrap(), was);
        shoot(&mut menu, "8-perfis");
        // a long list: scrolls after the outline, deletes only what's asked
        for day in 10..21 { menu.shelf.back_up(&menu.profiles[2].clone(), &format!("2026-12-{day}_18-30-00"), "manual").unwrap(); }
        menu.focus = Do::Restore;
        menu.key(Key::A, now);
        let Page::Backups(list) = &menu.page else { panic!() };
        assert_eq!(list.len(), 12);
        shoot(&mut menu, "9-backups");
        for _ in 0..7 { menu.key(Key::Down, now); }
        assert!(menu.scroll.0 != menu.scroll.1);
        let mut steps = 0;
        while menu.scroll.0 != menu.scroll.1 { menu.stale(); steps += 1; }
        assert!((4..40).contains(&steps));
        let row = menu.row_rect(7);
        assert!(row[1] >= LIST[1] && row[1] + row[3] <= LIST[1] + LIST[3]);
        shoot(&mut menu, "a-backups-rolados");
        for _ in 0..4 { menu.key(Key::Down, now); }
        assert_eq!(menu.focus, Do::Backup(11));
        menu.key(Key::Down, now);
        assert_eq!(menu.focus, Do::Close);
        menu.key(Key::Up, now);
        assert_eq!(menu.focus, Do::Backup(11));
        menu.drag(5000);
        assert!(menu.scroll == (0.0, 0.0) && menu.focus == Do::Backup(5));
        menu.key(Key::X, now);
        shoot(&mut menu, "b-apagar-backup");
        menu.key(Key::A, now);
        assert_eq!(menu.shelf.backups().len(), 12);
        let Page::Backups(list) = &menu.page else { panic!() };
        let gone = list[5].clone();
        for key in [Key::X, Key::Right, Key::A] { menu.key(key, now); }
        let left = menu.shelf.backups();
        assert!(left.len() == 11 && !left.contains(&gone) && !gone.dir.exists() && menu.focus == Do::Backup(5));
        // a finger on the row's own button asks too
        let row = menu.row_rect(2);
        menu.tap((row[0] + row[2] - 60, row[1] + 35), now);
        assert!(matches!(menu.modal, Some(Modal { yes: Some(Do::Discard(2)), .. })) && menu.focus == Do::Close);
        for key in [Key::B, Key::B] { menu.key(key, now); }
        assert!(matches!(menu.page, Page::Home));
        menu.focus = Do::Remove;
        for key in [Key::A, Key::Right, Key::A, Key::A] { menu.key(key, now); }
        assert_eq!((menu.profiles.len(), menu.picked), (2, 0));
        // a broken save isn't played over
        std::fs::write(dir.join("garden_plus.dat"), b"x").unwrap();
        menu.home(Do::Play);
        assert_eq!(menu.key(Key::A, now), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
