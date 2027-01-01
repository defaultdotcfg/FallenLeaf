//! the menu b4 the game: whose save to play, new ones, backups, a resident's looks and whether there's a newer port
use crate::canvas::{inside, Canvas, Rect, Side};
use crate::modes::{Modes, MODES};
use crate::portrait::{Part, Portraits};
use crate::profiles::{Backup, Profile, Shelf};
use crate::extras::{Extra, Extras, CAMERAS};
use crate::items::{Items, ALL, GROUPS, PICTURE};
use crate::pockets::{belongs, better, pile, piled, tool, EMPTY, KINDS as BELT, SLOTS, WALLET_MOST};
use crate::making::{Drawn, Making, MAP, NAMES, STEPS};
use crate::save::{Bag, BANK_MOST, Clothes, Looks, Resident, OWN, STARTERS};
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

/// what the keys that show what's kept from most come to, how many they are, and not which: this file is there for all to read
const SECRET: (u64, usize) = (0x3eb540668cab2c82, 8);
fn sum(keys: &[Key]) -> u64 {
    keys.iter().fold(0xCBF2_9CE4_8422_2325, |sum, &key| (sum ^ (key as u64 + 1)).wrapping_mul(0x100_0000_01B3))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Play(Profile),
    Leave,
    /// is there a newer one? the answer goes to `say`
    Look,
    /// the console's keyboard: what it's for, what's written so far and how much may be, the answer goes to `typed`
    Type(&'static str, String, u32),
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
    /// what's on top of the title, and one of those
    Mods,
    Switch(usize),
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
    /// what a resident has on them
    Bag,
    /// a place in the pockets, one less or one more there, and nothing at all
    Slot(usize),
    Count(usize, bool),
    Empty,
    /// the wallet, or the bank
    Bells(bool),
    /// the items to choose from: one of them, the group b4 or after, the page b4 or after, by name
    Thing(usize),
    Group(bool),
    Leaf(bool),
    Find,
    /// the groups to choose from, and one of them
    Filter,
    Kind(usize),
}

enum Page {
    Home,
    Backups(Vec<Backup>),
    Mods(Vec<Extra>),
    Looks { resident: usize, looks: Choice, row: usize },
    /// how a new profile is to begin
    Ways,
    Making(Box<Making>),
    Bag(Box<Packing>),
}

/// a resident's pockets and bells being changed
struct Packing {
    resident: usize,
    name: String,
    was: Bag,
    bag: Bag,
    choosing: Option<Choosing>,
}

/// an item being looked for, for that place
struct Choosing {
    slot: usize,
    group: usize,
    search: String,
    /// the group what's searched for has to be of
    within: usize,
    list: Vec<u16>,
    /// the groups that place has things of
    kinds: Vec<usize>,
    /// they're there to choose from, over what the outline was on
    filtering: Option<Do>,
}

/// how the items lie on their page
const ACROSS: usize = 3;
const PER_PAGE: usize = ACROSS * 9;
/// the group w/ the tools
const TOOLS: usize = 8;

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
    /// read from the title the first time they're needed
    items: Option<Items>,
    /// where in the items' list the last one was picked: the group, what was looked for and the item
    place: Option<(usize, String, u32)>,
    /// the last keys on the first page, and whether they brought up the pockets' button. Not kept: the next time it's hidden again
    lately: Vec<Key>,
    open: bool,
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
        why if why.starts_with("antes-dos-itens") => "antes de mudar itens e Bells",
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
            scroll: (0.0, 0.0), flash: None, portraits, version, changed: true, chosen: None, maker, luck, place: None, lately: Vec::new(), open: false, items: None,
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
        if let Page::Bag(packing) = &self.page {
            return packing.bag != packing.was;
        }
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
                let wide = if self.open { 308 } else { 640 };
                all.push(button([580, 432, 640, 72], Do::Play, "Jogar", true));
                if self.maker.is_some() && profile.trouble.is_none() && profile.residents.is_empty() {
                    all.push(button([580, 524, wide, 56], Do::Guided, "Montar cidade", true));
                } else {
                    all.push(button([580, 524, wide, 56], Do::Dress, "Mudar visual", seen));
                }
                if self.open {
                    all.push(button([912, 524, 308, 56], Do::Bag, "Itens e Bells", seen));
                }
                all.push(button([580, 598, 184, 56], Do::Keep, "Fazer backup", profile.played()));
                all.push(button([779, 598, 252, 56], Do::Restore, "Restaurar backup", true));
                all.push(button([1046, 598, 174, 56], Do::Remove, "Apagar perfil", profile.played() || profile.number.is_some()));
                all.push(button([830, 28, 230, 52], Do::Mods, "Mods", true));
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
            Page::Mods(list) => (0..list.len())
                .map(|n| button(self.row_rect(n), Do::Switch(n), "", true))
                .filter(|button| button.rect[1] + button.rect[3] > LIST[1] && button.rect[1] < LIST[1] + LIST[3])
                .chain([button([340, 614, 390, 50], Do::News, "Ver se há versão nova", true), button([750, 614, 190, 50], Do::Close, "Voltar", true)])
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
            Page::Bag(packing) => self.bag_buttons(packing),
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
            (_, Page::Home) => vec![("A", "Confirmar"), ("Y", "Mods"), ("+", "Sair")],
            (_, Page::Backups(_)) => vec![("A", "Restaurar"), ("X", "Apagar backup"), ("B", "Voltar")],
            (_, Page::Mods(_)) => vec![("A", "Ligar ou desligar"), ("Y", "Ver se há versão nova"), ("B", "Voltar")],
            (_, Page::Looks { .. }) => {
                let mut all = vec![("L/R", "Trocar de aba"), ("←/→", "Alterar"), ("A/X", "Salvar"), ("B", "Cancelar")];
                if self.profile().residents.len() > 1 {
                    all.push(("ZL/ZR", "Outro morador"));
                }
                all
            }
            (_, Page::Ways) => vec![("A", "Confirmar"), ("B", "Voltar")],
            (_, Page::Bag(packing)) if packing.choosing.as_ref().is_some_and(|choosing| choosing.filtering.is_some()) => vec![("A", "Escolher"), ("B", "Voltar")],
            (_, Page::Bag(packing)) if packing.choosing.is_some() => vec![("A", "Escolher"), ("L/R", "Outro grupo"), ("ZL/ZR", "Página"), ("Y", "Pesquisar"), ("+", "Filtrar"), ("X", "Esvaziar"), ("B", "Voltar")],
            (_, Page::Bag(_)) => {
                let mut all = vec![("A", "Escolher"), ("L/R", "Quantidade"), ("Y", "Esvaziar"), ("X", "Salvar"), ("B", "Cancelar")];
                if self.profile().residents.len() > 1 {
                    all.push(("ZL/ZR", "Outro morador"));
                }
                all
            }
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
        if matches!(self.page, Page::Home) {
            self.lately.push(key);
            let more = self.lately.len().saturating_sub(SECRET.1);
            self.lately.drain(..more);
            if self.lately.len() == SECRET.1 && sum(&self.lately) == SECRET.0 {
                self.lately.clear();
                self.open = !self.open;
                self.focus = if self.buttons().iter().any(|button| button.does == Do::Bag && button.on) { Do::Bag } else { Do::Play };
                return None;
            }
        }
        match &self.page {
            Page::Home => match key {
                Key::Y => return self.act(Do::Mods, stamp),
                Key::Plus => return self.act(Do::Leave, stamp),
                Key::L | Key::R => {
                    self.modes.turn(false, key == Key::R);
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
            Page::Mods(_) => match key {
                Key::Y => return self.act(Do::News, stamp),
                Key::B => return self.act(Do::Close, stamp),
                _ => {}
            },
            Page::Looks { .. } => return self.key_looks(key, stamp),
            Page::Making(making) if making.step == 3 => return self.key_looks(key, stamp),
            Page::Making(_) => return self.key_making(key, stamp),
            Page::Bag(_) => return self.key_bag(key, stamp),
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
                let who: Vec<&Resident> = self.profiles[self.picked].residents.iter().filter(|one| !one.clothes.contains(&OWN)).collect();
                let now = who.iter().position(|one| one.index == *resident).unwrap_or(0);
                if who.len() > 1 {
                    if choice(who[now]) != *looks {
                        self.say("Salve ou cancele as mudanças antes de trocar de morador.");
                        return None;
                    }
                    let next = who[(now + if key == Key::ZR { 1 } else { who.len() - 1 }) % who.len()];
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
        if matches!(self.page, Page::Bag(_)) {
            return text.map_or((), |text| self.typed_bag(&text));
        }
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
        (self.rows() as i32 * EACH - LIST[3]).max(0) as f32
    }

    fn slot_rect(n: usize) -> Rect {
        [48 + n as i32 % 2 * 600, 96 + n as i32 / 2 * 46, 584, 40]
    }

    /// the belt's places come after the pockets', and what's in hand after those
    fn belt_rect(n: usize) -> Rect {
        [135 + n as i32 * 157, 468, 151, 46]
    }

    fn there(bag: &mut Bag, n: usize) -> &mut u32 {
        match n.checked_sub(SLOTS) {
            None => &mut bag.slots[n],
            Some(n) if n < BELT => &mut bag.belt[n],
            Some(_) => &mut bag.hand,
        }
    }

    /// why that place can't be changed, if it can't
    fn kept_place(bag: &Bag, n: usize) -> Option<&'static str> {
        if n < SLOTS {
            return bag.held[n].then_some("O jogo está usando este item em um pedido. Ele só pode ser mexido lá.");
        }
        match bag.belt.get(n - SLOTS) {
            Some(&here) if here != EMPTY && !belongs(here) => Some("O armário está cheio e usa este lugar. Libere os últimos espaços dele no jogo."),
            None if bag.hand != EMPTY && !belongs(bag.hand) => Some("O que está na mão do personagem é emprestado. Ele só pode ser devolvido no jogo."),
            _ => None,
        }
    }

    /// that many are there, and there could be; none on an empty place or one the title keeps hold of
    fn many(bag: &Bag, n: usize) -> Option<(u32, u32, u32)> {
        let (kind, count, most) = pile(bag.slots[n]);
        (bag.slots[n] != EMPTY && !bag.held[n] && most > 1).then_some((kind, count, most.max(count)))
    }

    fn bag_buttons(&self, packing: &Packing) -> Vec<Button> {
        let mut all = Vec::new();
        if let Some(choosing) = &packing.choosing {
            if choosing.filtering.is_some() {
                for n in 0..choosing.kinds.len() {
                    all.push(button([48 + (n % ACROSS) as i32 * 398, 104 + (n / ACROSS) as i32 * 66, 388, 56], Do::Kind(n), "", true));
                }
                all.push(button([982, 598, 250, 60], Do::Back, "Voltar", true));
                return all;
            }
            let page = self.leaf();
            for n in (page * PER_PAGE..(page + 1) * PER_PAGE).take_while(|&n| n < choosing.list.len()) {
                let at = (n % PER_PAGE) as i32;
                all.push(button([48 + at % ACROSS as i32 * 398, 158 + at / ACROSS as i32 * 47, 388, 41], Do::Thing(n), "", true));
            }
            all.push(button([48, 94, 60, 48], Do::Group(false), "◄", true));
            all.push(button([1172, 94, 60, 48], Do::Group(true), "►", true));
            all.push(button([48, 598, 200, 60], Do::Find, "Pesquisar", true));
            all.push(button([260, 598, 180, 60], Do::Filter, "Filtrar", true));
            all.push(button([452, 598, 180, 60], Do::Empty, "Esvaziar", *Self::there(&mut packing.bag.clone(), choosing.slot) != EMPTY));
            all.push(button([660, 598, 60, 60], Do::Leaf(false), "◄", choosing.list.len() > PER_PAGE));
            all.push(button([890, 598, 60, 60], Do::Leaf(true), "►", choosing.list.len() > PER_PAGE));
            all.push(button([982, 598, 250, 60], Do::Back, "Voltar", true));
            return all;
        }
        for n in 0..SLOTS {
            let rect = Self::slot_rect(n);
            // (over the place itself, the first one under a finger counts)
            if let Some((_, count, most)) = Self::many(&packing.bag, n) {
                all.push(button([rect[0] + 440, rect[1], 48, 40], Do::Count(n, false), "", count > 1));
                all.push(button([rect[0] + 534, rect[1], 48, 40], Do::Count(n, true), "", count < most));
            }
            all.push(button(rect, Do::Slot(n), "", true));
        }
        for n in 0..=BELT {
            all.push(button(Self::belt_rect(n), Do::Slot(SLOTS + n), "", true));
        }
        all.push(button([48, 526, 584, 52], Do::Bells(false), "", true));
        all.push(button([648, 526, 584, 52], Do::Bells(true), "", true));
        all.push(button([560, 598, 326, 60], Do::Undress, "Cancelar", true));
        all.push(button([914, 598, 318, 60], Do::Save, "Salvar", true));
        all
    }

    /// which page of the items the outline is on
    fn leaf(&self) -> usize {
        match self.modal.as_ref().map_or(self.focus, |modal| modal.back) {
            Do::Thing(n) => n / PER_PAGE,
            _ => 0,
        }
    }

    fn key_bag(&mut self, key: Key, stamp: &str) -> Option<Outcome> {
        let Page::Bag(packing) = &mut self.page else { return None };
        let focus = self.focus;
        if let Some(choosing) = &packing.choosing {
            let count = choosing.list.len();
            if choosing.filtering.is_some() {
                let count = choosing.kinds.len();
                self.focus = match (key, focus) {
                    (Key::A, _) => return self.act(focus, stamp),
                    (Key::B | Key::Plus, _) => return self.act(Do::Back, stamp),
                    (Key::Left, Do::Kind(n)) => Do::Kind(n.saturating_sub(1)),
                    (Key::Right, Do::Kind(n)) => Do::Kind((n + 1).min(count - 1)),
                    (Key::Up, Do::Kind(n)) => Do::Kind(if n >= ACROSS { n - ACROSS } else { n }),
                    (Key::Down, Do::Kind(n)) if n + ACROSS < count => Do::Kind(n + ACROSS),
                    (Key::Down, Do::Kind(_)) => Do::Back,
                    (Key::Up, _) => Do::Kind(count - 1),
                    _ => focus,
                };
                return None;
            }
            let does = match (key, focus) {
                (Key::A, _) => focus,
                (Key::B, _) => Do::Back,
                (Key::X, _) => Do::Empty,
                (Key::Y, _) => Do::Find,
                (Key::Plus, _) => Do::Filter,
                (Key::L | Key::R, _) => Do::Group(key == Key::R),
                (Key::ZL | Key::ZR, _) => Do::Leaf(key == Key::ZR),
                // the items go on past the page
                (Key::Up, Do::Thing(n)) => Do::Thing(n.saturating_sub(if n >= ACROSS { ACROSS } else { 0 })),
                (Key::Down, Do::Thing(n)) if n + ACROSS < count => Do::Thing(n + ACROSS),
                // into a last row that's shorter
                (Key::Down, Do::Thing(n)) if n / ACROSS < (count - 1) / ACROSS => Do::Thing(count - 1),
                (Key::Left, Do::Thing(n)) => Do::Thing(n.saturating_sub(1)),
                (Key::Right, Do::Thing(n)) => Do::Thing((n + 1).min(count - 1)),
                _ => {
                    self.walk(key);
                    return None;
                }
            };
            if key != Key::A && matches!(does, Do::Thing(_)) {
                self.focus = does;
                return None;
            }
            return self.act(does, stamp);
        }
        match (key, focus) {
            (Key::A, _) => return self.act(focus, stamp),
            (Key::X, _) => return self.act(Do::Save, stamp),
            (Key::B, _) => return self.act(Do::Undress, stamp),
            (Key::Y, Do::Slot(_)) => return self.act(Do::Empty, stamp),
            (Key::L | Key::R, Do::Slot(n)) if n < SLOTS => return self.act(Do::Count(n, key == Key::R), stamp),
            (Key::ZL | Key::ZR, _) => {
                let who = &self.profiles[self.picked].residents;
                let now = who.iter().position(|one| one.index == packing.resident).unwrap_or(0);
                if who.len() > 1 {
                    if packing.bag != packing.was {
                        self.say("Salve ou cancele as mudanças antes de trocar de morador.");
                        return None;
                    }
                    let next = (now + if key == Key::ZR { 1 } else { who.len() - 1 }) % who.len();
                    self.open_bag(next);
                }
            }
            (Key::Up | Key::Down | Key::Left | Key::Right, _) => self.walk(key),
            _ => {}
        }
        None
    }

    /// the pockets of that one of the residents
    fn open_bag(&mut self, who: usize) {
        if self.items.is_none() {
            match Items::read(&self.shelf.root().join("update.cia")) {
                Ok(items) => self.items = Some(items),
                Err(error) => return self.say(tf("Não deu para abrir os itens: {0}.", &[&known(error)])),
            }
        }
        let profile = self.profile();
        let Some((resident, name)) = profile.residents.get(who).map(|one| (one.index, one.name.clone())) else { return };
        match self.shelf.bag(profile, resident) {
            Ok(bag) => (self.page, self.focus) = (Page::Bag(Box::new(Packing { resident, name, was: bag.clone(), bag, choosing: None })), Do::Slot(0)),
            Err(error) => self.say(tf("Não deu para abrir os itens: {0}.", &[&known(error)])),
        }
    }

    /// the list again, the outline on that item if it's there
    fn list_things(&mut self, item: u32) {
        let (Page::Bag(packing), Some(items)) = (&mut self.page, &self.items) else { return };
        let Some(choosing) = &mut packing.choosing else { return };
        if choosing.kinds.is_empty() {
            let there: Vec<usize> = (0x3000..0x4000).filter(|&item| belongs(item)).filter_map(|item| items.group(item)).collect();
            choosing.kinds = [ALL].into_iter().chain((0..GROUPS.len()).filter(|group| choosing.slot < SLOTS || there.contains(group))).collect();
        }
        let group = if choosing.search.is_empty() { choosing.group } else { choosing.within };
        choosing.list = items.list(group, &choosing.search);
        if choosing.slot >= SLOTS {
            // anything left and right take, the tools first
            choosing.list.retain(|&one| belongs(one.into()));
            choosing.list.sort_by_key(|&one| items.group(one.into()) != Some(TOOLS));
        }
        self.focus = match choosing.list.iter().position(|&one| u32::from(one) == item) {
            _ if choosing.list.is_empty() => Do::Find,
            at => Do::Thing(at.unwrap_or(0)),
        };
    }

    /// what the bag's own buttons do, none if it isn't one of those
    fn act_bag(&mut self, does: Do, stamp: &str) -> Option<Option<Outcome>> {
        let leaf = self.leaf();
        let Page::Bag(packing) = &mut self.page else { return None };
        match does {
            Do::Slot(slot) if Self::kept_place(&packing.bag, slot).is_some() => {
                let why = Self::kept_place(&packing.bag, slot).unwrap();
                self.say(why);
            }
            Do::Slot(slot) if slot >= SLOTS => {
                let here = *Self::there(&mut packing.bag, slot);
                packing.choosing = Some(Choosing { slot, group: ALL, search: String::new(), within: ALL, list: Vec::new(), kinds: Vec::new(), filtering: None });
                self.list_things(here);
            }
            Do::Slot(slot) => {
                let here = pile(packing.bag.slots[slot]).0;
                let group = self.items.as_ref().and_then(|items| items.group(here));
                // an empty place goes on from the last one picked
                let (group, search, here) = match (group, &self.place) {
                    (Some(group), _) => (group, String::new(), here),
                    (None, Some(place)) => place.clone(),
                    (None, None) => (0, String::new(), here),
                };
                packing.choosing = Some(Choosing { slot, group, search, within: ALL, list: Vec::new(), kinds: Vec::new(), filtering: None });
                self.list_things(here);
            }
            Do::Count(n, up) => {
                self.focus = Do::Slot(n);
                if let Some((kind, count, most)) = Self::many(&packing.bag, n) {
                    packing.bag.slots[n] = piled(kind, if up { (count + 1).min(most) } else { (count - 1).max(1) });
                }
            }
            Do::Empty => {
                let slot = match (&packing.choosing, self.focus) {
                    (Some(choosing), _) => choosing.slot,
                    (None, Do::Slot(n)) => n,
                    _ => return Some(None),
                };
                if let Some(why) = Self::kept_place(&packing.bag, slot) {
                    self.say(why);
                    return Some(None);
                }
                *Self::there(&mut packing.bag, slot) = EMPTY;
                (packing.choosing, self.focus) = (None, Do::Slot(slot));
            }
            Do::Thing(n) => {
                let Some(choosing) = packing.choosing.take() else { return Some(None) };
                if let Some(&item) = choosing.list.get(n) {
                    *Self::there(&mut packing.bag, choosing.slot) = item.into();
                    if choosing.slot < SLOTS {
                        self.place = Some((choosing.group, choosing.search, item.into()));
                    }
                }
                self.focus = Do::Slot(choosing.slot);
                // one there already keeps its place, this one would only fill the pockets
                let item = if choosing.slot < SLOTS { packing.bag.slots[choosing.slot] } else { EMPTY };
                let others = packing.bag.belt.iter().chain([&packing.bag.hand]);
                if tool(item).is_some() && others.into_iter().any(|&other| tool(other) == tool(item) && !better(item, other)) {
                    self.say("Já há uma ferramenta deste tipo no cinto. Esta vai ficar ocupando um espaço do bolso.");
                }
            }
            Do::Group(up) => {
                let Some(choosing) = &mut packing.choosing else { return Some(None) };
                // from a search back to the group it was in
                if choosing.search.is_empty() {
                    let (kinds, at) = (&choosing.kinds, choosing.kinds.iter().position(|&kind| kind == choosing.group).unwrap_or(0));
                    choosing.group = kinds[(at + if up { 1 } else { kinds.len() - 1 }) % kinds.len()];
                }
                choosing.search.clear();
                self.list_things(EMPTY);
            }
            Do::Leaf(up) => {
                let Some(choosing) = &packing.choosing else { return Some(None) };
                let pages = choosing.list.len().div_ceil(PER_PAGE);
                if pages > 0 {
                    self.focus = Do::Thing((leaf + if up { 1 } else { pages - 1 }) % pages * PER_PAGE);
                }
            }
            Do::Filter => {
                let Some(choosing) = &mut packing.choosing else { return Some(None) };
                let now = if choosing.search.is_empty() { choosing.group } else { choosing.within };
                choosing.filtering = Some(self.focus);
                self.focus = Do::Kind(choosing.kinds.iter().position(|&kind| kind == now).unwrap_or(0));
            }
            Do::Kind(n) => {
                let Some(choosing) = &mut packing.choosing else { return Some(None) };
                choosing.filtering = None;
                let kind = choosing.kinds.get(n).copied().unwrap_or(ALL);
                *if choosing.search.is_empty() { &mut choosing.group } else { &mut choosing.within } = kind;
                self.list_things(EMPTY);
            }
            Do::Back if packing.choosing.as_ref().is_some_and(|choosing| choosing.filtering.is_some()) => {
                if let Some(was) = packing.choosing.as_mut().and_then(|choosing| choosing.filtering.take()) {
                    self.focus = was;
                }
            }
            Do::Find => {
                let search = packing.choosing.as_ref().map_or(String::new(), |choosing| choosing.search.clone());
                return Some(Some(Outcome::Type(t("Parte do nome do item, como o jogo o escreve"), search, 20)));
            }
            Do::Back => {
                if let Some(choosing) = packing.choosing.take() {
                    self.focus = Do::Slot(choosing.slot);
                }
            }
            Do::Bells(bank) => {
                let (guide, now) = if bank { ("Bells no banco, até 999.999.999", packing.bag.bank) } else { ("Bells na carteira, até 99.999", packing.bag.wallet) };
                return Some(Some(Outcome::Type(t(guide), now.to_string(), 9)));
            }
            Do::Undress if packing.bag != packing.was => self.ask("Sair sem salvar os itens e os Bells? As mudanças serão perdidas.", Do::Undress),
            Do::Undress => self.home(Do::Bag),
            Do::Save if packing.bag == packing.was => self.home(Do::Play),
            Do::Save => {
                let (resident, bag) = (packing.resident, packing.bag.clone());
                match self.shelf.pack(&self.profile().clone(), resident, &bag, stamp) {
                    Ok(()) => {
                        self.home(Do::Play);
                        self.say("Itens e Bells salvos. O save de antes ficou guardado nos backups.");
                    }
                    Err(error) => self.say(tf("Nada foi mudado: {0}.", &[&known(error)])),
                }
            }
            _ => return None,
        }
        Some(None)
    }

    fn typed_bag(&mut self, text: &str) {
        let Page::Bag(packing) = &mut self.page else { return };
        if let Some(choosing) = &mut packing.choosing {
            (choosing.search, choosing.within) = (text.trim().to_owned(), ALL);
            self.list_things(EMPTY);
            return;
        }
        let Do::Bells(bank) = self.focus else { return };
        // however it's written, points and all
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        let Ok(bells) = digits.parse::<u64>() else { return self.say("Escreva a quantia só com números.") };
        if bank {
            packing.bag.bank = bells.min(BANK_MOST.into()) as u32;
        } else {
            packing.bag.wallet = bells.min(WALLET_MOST.into()) as u32;
            if bells > WALLET_MOST.into() {
                self.say("A carteira do jogo leva até 99.999 Bells. O resto pode ir no banco.");
            }
        }
    }

    fn draw_bag(&self, canvas: &mut Canvas, focus: Option<Do>, packing: &Packing) {
        let named = |item: u32| self.items.as_ref().and_then(|items| items.name(item)).unwrap_or(t("item do jogo")).to_owned();
        let row = |canvas: &mut Canvas, rect: Rect, does: Do| {
            if focus == Some(does) {
                Self::outline(canvas, rect, 14);
                canvas.fill(rect, 14, WARM, 255);
            } else {
                canvas.framed(rect, 14, CREAM, EDGE, 3);
            }
        };
        let icon = |canvas: &mut Canvas, item: u32, rect: Rect| {
            if let Some(pixels) = self.items.as_ref().and_then(|items| items.picture(item)) {
                canvas.cutout(&pixels, PICTURE as i32, rect);
            }
        };
        if let Some(choosing) = &packing.choosing {
            let kind = |kind: usize| t(match GROUPS.get(kind) {
                Some((name, _)) => name,
                None if choosing.slot >= SLOTS => "Tudo que vai no cinto",
                None => "Todos os itens",
            });
            if choosing.filtering.is_some() {
                canvas.text(t("Mostrar só"), 48, 54, 38, DARK, Side::Left);
                let now = if choosing.search.is_empty() { choosing.group } else { choosing.within };
                for one in self.bag_buttons(packing) {
                    let Do::Kind(n) = one.does else { continue };
                    row(canvas, one.rect, one.does);
                    // the one it's on has a dot too, not only another color
                    let on = choosing.kinds[n] == now;
                    if on {
                        canvas.fill([one.rect[0] + 18, one.rect[1] + 21, 14, 14], 7, GREEN, 255);
                    }
                    let left = if on { 44 } else { 20 };
                    canvas.text(&canvas.fitted(kind(choosing.kinds[n]), 23, one.rect[2] - left - 14), one.rect[0] + left, one.rect[1] + 28, 23, if on { GREEN } else { DARK }, Side::Left);
                }
                return;
            }
            canvas.text(t("Escolha um item"), 48, 54, 38, DARK, Side::Left);
            let title = match (choosing.search.is_empty(), choosing.within) {
                (true, _) => kind(choosing.group).to_owned(),
                (false, ALL) => tf("Busca: {0}", &[&choosing.search]),
                (false, within) => format!("{} · {}", tf("Busca: {0}", &[&choosing.search]), kind(within)),
            };
            canvas.text(&canvas.fitted(&title, 32, 760), 640, 118, 32, GREEN, Side::Middle);
            canvas.text(&tf("{0} no total", &[&grouped(choosing.list.len() as u32)]), 1156, 118, 21, FAINT, Side::Right);
            if choosing.list.is_empty() {
                canvas.text(t("Nenhum item com esse nome."), 640, 340, 28, SOFT, Side::Middle);
            }
            for one in self.bag_buttons(packing) {
                let Do::Thing(n) = one.does else { continue };
                row(canvas, one.rect, one.does);
                icon(canvas, choosing.list[n].into(), [one.rect[0] + 9, one.rect[1] + 3, 35, 35]);
                canvas.text(&canvas.fitted(&named(choosing.list[n].into()), 22, one.rect[2] - 66), one.rect[0] + 52, one.rect[1] + 21, 22, DARK, Side::Left);
            }
            let pages = choosing.list.len().div_ceil(PER_PAGE).max(1);
            canvas.text(&tf("{0} de {1}", &[&(self.leaf() + 1), &pages]), 805, 628, 24, DARK, Side::Middle);
            return;
        }
        canvas.text(&tf("Bolsa de {0}", &[&packing.name]), 48, 54, 38, DARK, Side::Left);
        if self.unsaved() {
            canvas.framed([1012, 32, 220, 44], 22, 0xFFF4D6, 0xE0A63C, 2);
            canvas.text(t("Ainda não salvo"), 1122, 54, 23, 0x8A5200, Side::Middle);
        }
        for (n, &item) in packing.bag.slots.iter().enumerate() {
            let rect = Self::slot_rect(n);
            row(canvas, rect, Do::Slot(n));
            let y = rect[1] + 20;
            canvas.text(&(n + 1).to_string(), rect[0] + 30, y, 18, SOFT, Side::Middle);
            if item == EMPTY {
                canvas.text(t("vazio"), rect[0] + 60, y, 22, SOFT, Side::Left);
                continue;
            }
            let many = Self::many(&packing.bag, n);
            icon(canvas, item, [rect[0] + 52, y - 18, 36, 36]);
            canvas.text(&canvas.fitted(&named(item), 23, if many.is_some() { 330 } else { 470 }), rect[0] + 98, y, 23, DARK, Side::Left);
            if let Some((_, count, most)) = many {
                for (sign, x, on) in [("-", 464, count > 1), ("+", 558, count < most)] {
                    canvas.text(sign, rect[0] + x, y - 1, 32, if on { ORANGE } else { EDGE }, Side::Middle);
                }
                canvas.text(&count.to_string(), rect[0] + 511, y, 24, GREEN, Side::Middle);
            }
        }
        canvas.text(t("Cinto"), 60, 491, 25, DARK, Side::Left);
        for (n, &item) in packing.bag.belt.iter().chain([&packing.bag.hand]).enumerate() {
            let rect = Self::belt_rect(n);
            row(canvas, rect, Do::Slot(SLOTS + n));
            let (held, taken) = (n == BELT, item != EMPTY && !belongs(item) && n < BELT);
            if item == EMPTY || taken {
                let label = if held { "mão vazia" } else if taken { "armário" } else { "vazio" };
                canvas.text(t(label), rect[0] + rect[2] / 2, 491, 19, SOFT, Side::Middle);
                continue;
            }
            icon(canvas, item, [rect[0] + 6, 473, 36, 36]);
            if held {
                canvas.text(t("na mão"), rect[0] + 46, 502, 14, GREEN, Side::Left);
            }
            canvas.text(&canvas.fitted(&named(item), 17, rect[2] - 50), rect[0] + 46, if held { 484 } else { 491 }, 17, if held { GREEN } else { DARK }, Side::Left);
        }
        for (bank, label, bells) in [(false, "Carteira", packing.bag.wallet), (true, "Banco", packing.bag.bank)] {
            let rect = [48 + bank as i32 * 600, 526, 584, 52];
            row(canvas, rect, Do::Bells(bank));
            canvas.text(t(label), rect[0] + 20, 552, 25, DARK, Side::Left);
            canvas.text(&tf("{0} Bells", &[&grouped(bells)]), rect[0] + 564, 552, 26, GREEN, Side::Right);
        }
    }

    /// how many rows a page that's a list has
    fn rows(&self) -> usize {
        match &self.page { Page::Backups(list) => list.len(), Page::Mods(list) => list.len(), _ => 0 }
    }

    fn row_do(&self, n: usize) -> Do {
        if matches!(self.page, Page::Mods(_)) { Do::Switch(n) } else { Do::Backup(n) }
    }

    /// has that row of the backups in sight
    fn reveal(&mut self, n: usize) {
        let top = (n as i32 * EACH) as f32;
        self.scroll.1 = self.scroll.1.min(top).max(top + (EACH - LIST[3]) as f32).clamp(0.0, self.most_scroll());
    }

    /// a finger that moved up or down by that many pixels
    pub fn drag(&mut self, down: i32) {
        let count = self.rows();
        if self.modal.is_some() || count == 0 {
            return;
        }
        let to = (self.scroll.1 - down as f32).clamp(0.0, self.most_scroll());
        (self.scroll, self.changed) = ((to, to), true);
        // the outline stays where it can be seen
        if let Do::Backup(n) | Do::Switch(n) = self.focus {
            let (least, most) = ((to / EACH as f32).ceil() as usize, ((to as i32 + LIST[3]) / EACH - 1).max(0) as usize);
            self.focus = self.row_do(n.clamp(least, most.max(least)).min(count - 1));
        }
    }

    /// the outline to the closest button that way
    fn walk(&mut self, key: Key) {
        // on the bag's lines left and right go to the next one there, some below is nearer
        if let (None, Page::Bag(packing), Key::Left | Key::Right) = (&self.modal, &self.page, key) {
            let right = key == Key::Right;
            let to = |n: usize, first: usize, last: usize| if right { (n + 1).min(last) } else { n.saturating_sub(1).max(first) };
            let to = match self.focus {
                _ if packing.choosing.is_some() => None,
                Do::Slot(n) if n < SLOTS => Some(Do::Slot(to(n, n & !1, n | 1))),
                Do::Slot(n) => Some(Do::Slot(to(n, SLOTS, SLOTS + BELT))),
                Do::Bells(_) => Some(Do::Bells(right)),
                Do::Undress | Do::Save => Some(if right { Do::Save } else { Do::Undress }),
                _ => None,
            };
            if let Some(to) = to {
                self.focus = to;
                return;
            }
        }
        // the first page is lines of buttons next to the cards: left and right stay on the line, up and down go to the next one
        let card = matches!(self.focus, Do::Pick(_) | Do::New);
        if let (None, Page::Home, false) = (&self.modal, &self.page, card && matches!(key, Key::Up | Key::Down)) {
            // (the one for how fast it goes is L's and R's)
            let all: Vec<Button> = self.buttons().into_iter().filter(|b| b.on && !matches!(b.does, Do::Power | Do::Pick(_) | Do::New)).collect();
            let from = self.buttons().iter().find(|b| b.does == self.focus).map_or([580, 432, 640, 72], |b| b.rect);
            let middle = |rect: Rect, side: usize| rect[side] + rect[side + 2] / 2;
            let aside = |b: &&Button| (middle(b.rect, 0) - middle(from, 0)).abs();
            let to = match key {
                Key::Right if card => all.iter().min_by_key(|b| ((middle(b.rect, 1) - middle(from, 1)).abs(), b.rect[0])),
                Key::Left | Key::Right => all.iter().filter(|b| b.rect[1] == from[1] && b.rect[0] != from[0] && (b.rect[0] > from[0]) == (key == Key::Right)).min_by_key(aside),
                _ => {
                    let down = key == Key::Down;
                    let far = |b: &Button| if down { b.rect[1] - from[1] } else { from[1] - b.rect[1] };
                    all.iter().filter(|b| far(b) > 0).min_by_key(|b| (far(b), aside(b)))
                }
            };
            if let Some(to) = to {
                self.focus = to.does;
            } else if key == Key::Left && !card {
                self.first = self.first.min(self.picked).max((self.picked + 1).saturating_sub(CARDS));
                self.focus = Do::Pick(self.picked);
            }
            return;
        }
        // the lists go on past what's shown
        let (at, count) = match (&self.page, self.focus) {
            _ if self.modal.is_some() => (0, 0),
            (Page::Home, Do::Pick(n)) => (n, self.profiles.len() + 1),
            (Page::Home, Do::New) => (self.profiles.len(), self.profiles.len() + 1),
            (Page::Backups(_), Do::Backup(n)) | (Page::Mods(_), Do::Switch(n)) => (n, self.rows()),
            (Page::Backups(_), Do::Close) | (Page::Mods(_), Do::Close | Do::News) if key == Key::Up => (self.rows(), self.rows() + 1),
            _ => (0, 0),
        };
        if count > 0 && (key == Key::Up && at > 0 || key == Key::Down && at + 1 < count) {
            let to = if key == Key::Up { at - 1 } else { at + 1 };
            if self.rows() > 0 {
                self.focus = self.row_do(to);
                return self.reveal(to);
            }
            self.first = self.first.min(to).max((to + 1).saturating_sub(CARDS));
            self.focus = Do::New;
            if to < self.profiles.len() {
                (self.picked, self.focus) = (to, Do::Pick(to));
            }
            return;
        }
        if card && matches!(self.page, Page::Home) && self.modal.is_none() {
            return;
        }
        // (the rows may still be on their way, where they are says nothing)
        if let (None, Page::Backups(_), Do::Backup(_)) | (None, Page::Mods(_), Do::Switch(_)) = (&self.modal, &self.page, self.focus) {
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
            .filter(|button| button.on && button.does != self.focus && !matches!(button.does, Do::Discard(_) | Do::Species(_) | Do::Turn(..) | Do::Count(..) | Do::Group(_)))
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
            self.focus = does;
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
        let listed = |does: Do| matches!(does, Do::Backup(_) | Do::Discard(_) | Do::Switch(_));
        let does = self.buttons().into_iter().find(|button| button.on && inside(button.rect, at) && (!listed(button.does) || inside(LIST, at)))?.does;
        self.changed = true;
        self.focus = match does {
            Do::Turn(row, _) | Do::Try(row, _) => Do::Row(row),
            Do::Discard(n) => Do::Backup(n),
            // the page it's on is told by it
            Do::Leaf(_) | Do::Power => self.focus,
            does => does,
        };
        self.act(does, stamp)
    }

    fn act(&mut self, does: Do, stamp: &str) -> Option<Outcome> {
        if self.modal.is_none() && self.act_making(does, stamp) {
            return None;
        }
        if self.modal.is_none() {
            if let Some(outcome) = self.act_bag(does, stamp) {
                return outcome;
            }
        }
        match does {
            Do::Bag => self.open_bag(0),
            // (the bag's own, seen to above)
            Do::Slot(_) | Do::Count(..) | Do::Empty | Do::Bells(_) | Do::Thing(_) | Do::Group(_) | Do::Leaf(_) | Do::Find | Do::Filter | Do::Kind(_) => {}
            Do::Tongue => words::speak(words::now() + 1),
            Do::Power => self.modes.handheld = (self.modes.handheld + 1) % MODES.len(),
            Do::Write => {
                let Page::Making(making) = &self.page else { return None };
                return Some(if making.step == 0 { Outcome::Type(t("Seu nome, até 8 letras"), making.name.clone(), 8) } else { Outcome::Type(t("Nome da cidade, até 8 letras"), making.town.clone(), 8) });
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
                let open = self.profile().residents.iter().find(|one| !one.clothes.contains(&OWN)).map(|one| (one.index, choice(one)));
                match open {
                    Some((resident, looks)) => (self.page, self.focus) = (Page::Looks { resident, looks, row: 0 }, Do::Row(0)),
                    None => self.say("O visual só pode ser mudado aqui com as roupas iniciais. Depois de vestir outra peça no jogo, esta opção fica bloqueada."),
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
            Do::Mods => {
                let extras = Extras::new(self.shelf.root());
                let mut list = extras.list();
                list.push(Extra { key: CAMERAS.into(), name: "Câmeras do FallenLeaf".into(), tells: "Segurar Cima: outras câmeras e primeira pessoa".into(), who: String::new(), on: extras.on(CAMERAS) });
                self.focus = Do::Switch(0);
                (self.page, self.scroll) = (Page::Mods(list), (0.0, 0.0));
            }
            Do::Switch(n) => {
                let mut extras = Extras::new(self.shelf.root());
                let Page::Mods(list) = &mut self.page else { return None };
                let one = list.get_mut(n)?;
                match extras.turn(&one.key) {
                    Ok(()) => one.on = extras.on(&one.key),
                    Err(error) => self.say(tf("Não consegui guardar a mudança: {0}.", &[&error])),
                }
            }
            Do::News => {
                self.say("Procurando uma versão nova...");
                return Some(Outcome::Look);
            }
            Do::Close => match self.modal.take() {
                Some(modal) => self.focus = modal.back,
                None if matches!(self.page, Page::Ways) => self.home(Do::New),
                None if matches!(self.page, Page::Mods(_)) => self.home(Do::Mods),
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
            (Do::Undress, _) => self.home(if matches!(self.page, Page::Bag(_)) { Do::Bag } else { Do::Dress }),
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
            Page::Mods(_) => self.draw_mods(canvas, focus),
            Page::Looks { .. } => self.draw_looks(canvas, focus),
            Page::Ways => self.draw_ways(canvas, focus),
            Page::Making(_) => self.draw_making(canvas, focus),
            Page::Bag(packing) => self.draw_bag(canvas, focus, packing),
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
            self.draw_power(canvas);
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
    fn draw_power(&self, canvas: &mut Canvas) {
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
        let size = if matches!(button.does, Do::Play) { 36 } else if matches!(button.does, Do::Turn(..) | Do::Species(_)) { 40 } else if matches!(button.does, Do::Keep | Do::Restore | Do::Remove) { 24 } else { 26 };
        // the console's letters are wider than some: always w/ room on both sides
        let size = (16..=size).rev().find(|&size| canvas.length(&button.label, size) + 32 <= width).unwrap_or(size);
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
        self.draw_scroll(canvas);
    }

    /// what's on top of the title: a switch at the right of each, and whose it is
    fn draw_mods(&self, canvas: &mut Canvas, focus: Option<Do>) {
        let Page::Mods(list) = &self.page else { return };
        canvas.text("Mods", 140, 46, 40, DARK, Side::Left);
        canvas.text(t("Vale a partir da próxima vez que o jogo abrir."), 140, 84, 20, SOFT, Side::Left);
        if list.is_empty() {
            canvas.text(t("Nenhum mod no cartão"), 640, 320, 32, DARK, Side::Middle);
            canvas.text(t("Cada mod é uma pasta dentro de switch/acnl/mods."), 640, 366, 22, SOFT, Side::Middle);
            return;
        }
        canvas.text(&tf("{0} de {1} ligados", &[&list.iter().filter(|one| one.on).count(), &list.len()]), 1140, 62, 26, FAINT, Side::Right);
        canvas.clip = (LIST[1] - 8, LIST[1] + LIST[3] + 2);
        for (n, one) in list.iter().enumerate() {
            let rect = self.row_rect(n);
            if rect[1] + rect[3] + 8 < canvas.clip.0 || rect[1] - 8 > canvas.clip.1 {
                continue;
            }
            if focus == Some(Do::Switch(n)) {
                Self::outline(canvas, rect, 16);
                Self::pointer(canvas, rect);
                canvas.fill(rect, 16, WARM, 255);
            } else {
                canvas.framed(rect, 16, CREAM, EDGE, 3);
            }
            let ink = if one.on { DARK } else { SOFT };
            canvas.text(&canvas.fitted(&known(one.name.clone()), 25, 520), 164, rect[1] + 23, 25, ink, Side::Left);
            canvas.text(&canvas.fitted(&known(one.tells.clone()), 19, 640), 164, rect[1] + 51, 19, SOFT, Side::Left);
            let whose = if one.who.is_empty() { String::new() } else { tf("por {0}", &[&one.who]) };
            canvas.text(&canvas.fitted(&whose, 18, 200), 890, rect[1] + 23, 18, FAINT, Side::Right);
            // told by where the knob is and by the word, not by the color alone
            let [left, top, wide, high] = [1026, rect[1] + 19, 64, 32];
            canvas.fill([left, top, wide, high], 16, if one.on { GREEN } else { 0xC9BDA6 }, 255);
            canvas.fill([if one.on { left + wide - 28 } else { left + 4 }, top + 4, 24, 24], 12, 0xFFFFFF, 255);
            canvas.text(t(if one.on { "Ligado" } else { "Desligado" }), 1014, rect[1] + 35, 20, if one.on { GREEN } else { SOFT }, Side::Right);
        }
        canvas.clip = (0, 720);
        self.draw_scroll(canvas);
    }

    fn draw_scroll(&self, canvas: &mut Canvas) {
        let most = self.most_scroll();
        if most > 0.0 {
            let [_, top, _, height] = LIST;
            let size = height * height / (self.rows() as i32 * EACH);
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
        // there's room on both sides of what's on the buttons, in every language
        for ways in words::WORDS.iter().filter(|ways| ["Fazer backup", "Restaurar backup", "Apagar perfil"].contains(&ways[0])) {
            let width = menu.buttons().iter().find(|b| b.rect[1] == 598 && b.does == match ways[0] { "Fazer backup" => Do::Keep, "Restaurar backup" => Do::Restore, _ => Do::Remove }).unwrap().rect[2];
// (the console's letters are up to a third wider than the ones here)
            for word in ways { assert!(plain.length(word, 24) * 4 / 3 + 12 <= width, "{word}"); }
        }
        assert!(menu.key(Key::L, "").is_none() && menu.modes.mode().key == "equilibrado");
        shoot(&mut menu, "p2-equilibrado");
        menu.key(Key::L, "");
        assert_eq!(menu.modes.mode().key, "economico");
        shoot(&mut menu, "p3-economico");
        menu.key(Key::L, "");
        assert_eq!(menu.modes.mode().key, "economico");
        // the outline never gets there, the finger and L and R do
        for from in menu.buttons() {
            for key in [Key::Up, Key::Down, Key::Left, Key::Right] {
                menu.focus = from.does;
                if from.does != Do::Power { menu.key(key, ""); assert!(menu.focus != Do::Power); }
            }
        }
        menu.focus = Do::Play;
        menu.tap((200, 698), "");
        assert_eq!((menu.modes.mode().key, menu.focus), ("equilibrado", Do::Play));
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
        assert_eq!(menu.key(Key::A, now), Some(Outcome::Type("Seu nome, até 8 letras", String::new(), 8)));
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
        assert!(matches!(menu.key(Key::A, now), Some(Outcome::Type(..))));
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
        // none on the card yet
        menu.key(Key::Y, now);
        assert!(menu.rows() == 0 && menu.focus == Do::Close);
        shoot(&mut menu, "1-mods-nenhum");
        for key in [Key::Up, Key::Down, Key::Left, Key::Right] { menu.key(key, now); }
        menu.key(Key::B, now);
        assert_eq!(menu.focus, Do::Mods);
        for n in 1..=13 { std::fs::create_dir_all(root.join(format!("mods/zz{n:02}/romfs/a"))).unwrap(); }
        // what's on top of the title, each w/ its switch, kept on the card at once
        std::fs::create_dir_all(root.join("mods/Traducao/romfs/Script")).unwrap();
        std::fs::write(root.join("mods/Traducao/mod.txt"), "nome=Um mod com um nome bem comprido, que nem cabe na linha toda\nautor=Quem quer que tenha feito isto\n").unwrap();
        menu.key(Key::Y, now);
        assert!(menu.focus == Do::Switch(0) && menu.rows() == 14);
        shoot(&mut menu, "1-mods");
        let on = |menu: &Launcher, n: usize| { let Page::Mods(list) = &menu.page else { panic!() }; list[n].on };
        menu.key(Key::A, now);
        assert!(!on(&menu, 0) && !Extras::new(&root).on("Traducao") && Extras::new(&root).folders().len() == 13);
        for n in 1..=5 { menu.key(Key::Down, now); assert_eq!(menu.focus, Do::Switch(n)); }
        menu.key(Key::A, now);
        assert!(!on(&menu, 5) && !Extras::new(&root).on("zz05"));
        shoot(&mut menu, "1-mods-desligados");
        for _ in 0..8 { menu.key(Key::Down, now); }
        while menu.scroll.0 != menu.scroll.1 { menu.stale(); }
        assert_eq!(menu.focus, Do::Switch(13));
        shoot(&mut menu, "1-mods-fim");
        menu.key(Key::Down, now);
        assert_eq!(menu.focus, Do::Close);
        menu.key(Key::Left, now);
        assert_eq!(menu.focus, Do::News);
        menu.key(Key::Up, now);
        assert_eq!(menu.focus, Do::Switch(13));
        // by finger, and back on
        menu.drag(5000);
        menu.tap((600, 160), now);
        assert!(on(&menu, 0) && Extras::new(&root).on("Traducao"));
        assert_eq!(menu.key(Key::Y, now), Some(Outcome::Look));
        menu.say("Você já tem a versão mais nova.");
        menu.key(Key::B, now);
        assert!(menu.modal.is_none() && matches!(menu.page, Page::Mods(_)));
        menu.key(Key::B, now);
        assert_eq!(menu.focus, Do::Mods);
        menu.key(Key::B, now);
        assert_eq!(menu.focus, Do::Play);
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
        for button in menu.buttons() { assert!(seen.contains(&button.does) != (button.does == Do::Power), "{:?}", button.does) }
        // left and right never leave the line but for the cards
        for from in menu.buttons().into_iter().filter(|b| !matches!(b.does, Do::Power | Do::Pick(_) | Do::New)) {
            for key in [Key::Left, Key::Right] {
                menu.focus = from.does;
                menu.walk(key);
                let to = menu.buttons().into_iter().find(|b| b.does == menu.focus).unwrap();
                assert!(to.rect[1] == from.rect[1] || key == Key::Left && matches!(to.does, Do::Pick(_)), "{:?} {:?}", from.does, to.does);
            }
        }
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
        // what's on the player, w/ the title's own items
        let bag_there = |menu: &Launcher| menu.buttons().iter().any(|button| button.does == Do::Bag);
        assert!(!bag_there(&menu));
        for _ in 0..3 { for key in [Key::L, Key::R, Key::Down] { menu.key(key, now); } }
        assert!(!bag_there(&menu) && matches!(menu.page, Page::Home));
        // which keys they are is told from outside: there and back again
        if let Ok(keys) = std::env::var("KEYS") {
            const KEYS: [Key; 13] = [Key::Up, Key::Down, Key::Left, Key::Right, Key::A, Key::B, Key::X, Key::Y, Key::L, Key::R, Key::ZL, Key::ZR, Key::Plus];
            for there in [true, false] {
                for key in keys.split(' ') { menu.key(KEYS.into_iter().find(|one| format!("{one:?}") == key).unwrap(), now); }
                assert_eq!((bag_there(&menu), menu.focus), (there, if there { Do::Bag } else { Do::Play }));
            }
            println!("a sequencia abre e fecha");
        }
        menu.open = true;
        if let Ok(update) = std::env::var("UPDATE") {
            menu.focus = Do::Bag;
            menu.key(Key::A, now);
            assert!(menu.modal.is_some() && matches!(menu.page, Page::Home));
            menu.key(Key::A, now);
            let _ = std::fs::hard_link(&update, root.join("update.cia")).or_else(|_| std::fs::copy(&update, root.join("update.cia")).map(|_| ()));
            let start = std::time::Instant::now();
            menu.key(Key::A, now);
            println!("itens abertos em {:?}", start.elapsed());
            let bag = |menu: &Launcher| match &menu.page { Page::Bag(packing) => packing.bag.clone(), _ => panic!() };
            let own = bag(&menu);
            assert_eq!(menu.focus, Do::Slot(0));
            menu.key(Key::A, now);
            shoot(&mut menu, "i-itens");
            // the groups to choose from: there and back leaves it as it was, one picked is the list
            menu.key(Key::Right, now);
            for key in [Key::Plus, Key::B] { menu.key(key, now); }
            assert_eq!(menu.focus, Do::Thing(1));
            let group = |menu: &Launcher| { let Page::Bag(packing) = &menu.page else { panic!() }; packing.choosing.as_ref().unwrap().group };
            let was = group(&menu);
            menu.key(Key::Plus, now);
            shoot(&mut menu, "i-itens-filtro");
            menu.focus = Do::Kind(13);
            menu.key(Key::A, now);
            assert_eq!((group(&menu), menu.focus), (12, Do::Thing(0)));
            for key in [Key::Plus, Key::Down, Key::Down, Key::Down, Key::Down] { menu.key(key, now); }
            assert_eq!(menu.focus, Do::Back);
            menu.key(Key::Up, now);
            assert_eq!(menu.focus, Do::Kind(20));
            menu.focus = Do::Kind(was + 1);
            menu.key(Key::A, now);
            assert_eq!(group(&menu), was);
            for key in [Key::ZR, Key::ZR, Key::Down, Key::Right] { menu.key(key, now); }
            assert_eq!(menu.focus, Do::Thing(PER_PAGE * 2 + ACROSS + 1));
            shoot(&mut menu, "j-itens-pagina");
            for _ in 0..11 { menu.key(Key::R, now); }
            shoot(&mut menu, "k-itens-conchas");
            assert!(matches!(menu.key(Key::Y, now), Some(Outcome::Type(_, _, 20))));
            menu.typed(Some("xyzxyz".into()));
            assert_eq!(menu.focus, Do::Find);
            shoot(&mut menu, "l-busca-vazia");
            menu.typed(Some("orange".into()));
            shoot(&mut menu, "m-busca");
            menu.typed(Some("sand dollar".into()));
            menu.key(Key::A, now);
            assert_eq!((bag(&menu).slots[0], menu.focus), (0x2094, Do::Slot(0)));
            for _ in 0..30 { menu.key(Key::R, now); }
            assert_eq!(bag(&menu).slots[0], 0x13_2094);
            menu.key(Key::L, now);
            // fruit goes to its basket, fish are ten at the most
            for (slot, name, many) in [(1, "perfect orange", 0x13_2026), (2, "carp", 0x9_0000), (3, "golden axe", 0x334F)] {
                menu.focus = Do::Slot(slot);
                menu.key(Key::A, now);
                menu.key(Key::Y, now);
                menu.typed(Some(name.into()));
                menu.key(Key::A, now);
                for _ in 0..30 { menu.key(Key::R, now); }
                let item = bag(&menu).slots[slot];
                assert!(item == many || slot == 2 && item & 0xFFFF_0000 == many, "{name}: {item:x}");
            }
            // the belt: any tool in any place, and a second one in the pockets says so
            menu.focus = Do::Slot(SLOTS);
            menu.key(Key::A, now);
            let Page::Bag(packing) = &menu.page else { panic!() };
            let list = packing.choosing.as_ref().unwrap().list.clone();
            println!("cinto: {} ferramentas {list:x?}", list.len());
            assert!((0x334C..0x3364).all(|one| list.contains(&one) == (one % 4 != 0)) && list.contains(&0x3365) && list.contains(&0x3366));
            assert!(tool(list[17].into()).is_some() && list.iter().collect::<std::collections::BTreeSet<_>>().len() == list.len());
            shoot(&mut menu, "n-cinto-lista");
            // by name and by group there too
            assert!(matches!(menu.key(Key::Y, now), Some(Outcome::Type(_, _, 20))));
            menu.typed(Some("hammer".into()));
            let found = |menu: &Launcher| { let Page::Bag(packing) = &menu.page else { panic!() }; packing.choosing.as_ref().unwrap().list.clone() };
            assert_eq!(found(&menu), [0x3365]);
            menu.typed(Some("a".into()));
            let some = found(&menu).len();
            menu.key(Key::Plus, now);
            shoot(&mut menu, "n-cinto-filtro");
            assert_eq!(menu.focus, Do::Kind(0));
            for key in [Key::Right, Key::A] { menu.key(key, now); }
            assert!((1..some).contains(&found(&menu).len()) && found(&menu).iter().all(|&one| tool(one.into()).is_some() || belongs(one.into())));
            shoot(&mut menu, "n-cinto-busca");
            menu.key(Key::R, now);
            assert_eq!(found(&menu), list);
            menu.key(Key::R, now);
            assert!(found(&menu).len() < list.len());
            menu.key(Key::L, now);
            menu.focus = Do::Thing(list.iter().position(|&one| one == 0x3365).unwrap());
            shoot(&mut menu, "n-cinto-lista2");
            menu.key(Key::A, now);
            assert_eq!((bag(&menu).belt[0], menu.focus), (0x3365, Do::Slot(SLOTS)));
            // an axe where rods were, and what's in hand changed and put away
            menu.focus = Do::Slot(SLOTS + 2);
            menu.key(Key::A, now);
            menu.focus = Do::Thing(list.iter().position(|&one| one == 0x334F).unwrap());
            menu.key(Key::A, now);
            assert_eq!(bag(&menu).belt[2], 0x334F);
            menu.focus = Do::Slot(SLOTS + BELT);
            menu.key(Key::A, now);
            menu.focus = Do::Thing(list.iter().position(|&one| one == 0x3357).unwrap());
            menu.key(Key::A, now);
            assert_eq!(bag(&menu).hand, 0x3357);
            shoot(&mut menu, "n-cinto-mao");
            menu.key(Key::Y, now);
            assert_eq!((bag(&menu).hand, menu.modal.is_some()), (EMPTY, false));
            shoot(&mut menu, "n-cinto-vazia");
            menu.focus = Do::Slot(3);
            for key in [Key::A, Key::A] { menu.key(key, now); }
            assert!(menu.modal.is_some() && bag(&menu).slots[3] == 0x334F);
            shoot(&mut menu, "n-cinto-aviso");
            menu.key(Key::A, now);
            menu.focus = Do::Slot(SLOTS + 1);
            for key in [Key::A, Key::A, Key::Y] { menu.key(key, now); }
            assert_eq!(bag(&menu).belt[1], EMPTY);
            // what's lent, and a full closet's, stay
            let Page::Bag(packing) = &mut menu.page else { panic!() };
            let was = packing.bag.clone();
            (packing.bag.hand, packing.bag.belt[2], packing.bag.belt[3], packing.bag.belt[4]) = (0x3358, EMPTY, 0x2500, 0x335F);
            shoot(&mut menu, "n-cinto");
            for n in [BELT, 3] {
                menu.focus = Do::Slot(SLOTS + n);
                for key in [Key::A, Key::Y] { menu.key(key, now); assert!(menu.modal.is_some()); menu.key(Key::A, now); }
            }
            let Page::Bag(packing) = &mut menu.page else { panic!() };
            assert_eq!((packing.bag.belt[3], packing.bag.hand), (0x2500, 0x3358));
            packing.bag = was;
            // by finger
            let rect = Launcher::slot_rect(1);
            menu.tap((rect[0] + 464, rect[1] + 20), now);
            assert_eq!((bag(&menu).slots[1], menu.focus), (0x12_2026, Do::Slot(1)));
            // the bells
            menu.focus = Do::Bells(false);
            assert!(matches!(menu.key(Key::A, now), Some(Outcome::Type(_, _, 9))));
            menu.typed(Some("150.000".into()));
            assert!(menu.modal.is_some() && bag(&menu).wallet == 99_999);
            menu.key(Key::A, now);
            menu.focus = Do::Bells(true);
            menu.typed(Some("1234567".into()));
            shoot(&mut menu, "n-bolsa");
            // left and right stay on their own line
            for (from, key, to) in [(SLOTS + 1, Key::Left, SLOTS), (SLOTS + 1, Key::Right, SLOTS + 2), (SLOTS, Key::Left, SLOTS), (SLOTS + BELT, Key::Left, SLOTS + BELT - 1), (SLOTS + BELT, Key::Right, SLOTS + BELT), (1, Key::Left, 0), (15, Key::Left, 14), (14, Key::Right, 15), (14, Key::Left, 14)] {
                menu.focus = Do::Slot(from);
                menu.key(key, now);
                assert_eq!(menu.focus, Do::Slot(to), "{from}");
            }
            for (from, key, to) in [(Do::Bells(true), Key::Left, Do::Bells(false)), (Do::Bells(false), Key::Right, Do::Bells(true)), (Do::Save, Key::Left, Do::Undress), (Do::Undress, Key::Left, Do::Undress)] {
                menu.focus = from;
                menu.key(key, now);
                assert_eq!(menu.focus, to);
            }
            // everything on the page can be reached
            let mut seen = vec![menu.focus];
            for _ in 0..24 { for key in [Key::Up, Key::Down, Key::Left, Key::Right] { for from in seen.clone() {
                menu.focus = from;
                menu.walk(key);
                if !seen.contains(&menu.focus) { seen.push(menu.focus) }
            } } }
            for button in menu.buttons().iter().filter(|button| !matches!(button.does, Do::Count(..))) { assert!(seen.contains(&button.does), "{:?}", button.does) }
            // out w/o saving asks, no stays
            menu.key(Key::B, now);
            shoot(&mut menu, "o-bolsa-sair");
            menu.key(Key::A, now);
            menu.focus = Do::Slot(3);
            menu.key(Key::Y, now);
            assert_eq!(bag(&menu).slots[3], EMPTY);
            // an empty place's list opens where the last one was picked, page and all
            let picked = |menu: &Launcher| match (&menu.page, menu.focus) {
                (Page::Bag(packing), Do::Thing(n)) => packing.choosing.as_ref().map(|choosing| (choosing.list[n], choosing.list.len(), n)),
                _ => None,
            };
            menu.key(Key::A, now);
            assert_eq!(picked(&menu).unwrap().0, 0x334F);
            menu.key(Key::L, now);
            menu.key(Key::L, now);
            menu.key(Key::ZR, now);
            let there = picked(&menu);
            menu.key(Key::A, now);
            menu.key(Key::Y, now);
            menu.key(Key::A, now);
            assert!(picked(&menu) == there && menu.leaf() == 1, "{there:?}");
            menu.key(Key::B, now);
            assert_eq!((bag(&menu).slots[3], menu.focus), (EMPTY, Do::Slot(3)));
            let wanted = bag(&menu);
            menu.key(Key::X, now);
            shoot(&mut menu, "p-bolsa-salva");
            menu.key(Key::A, now);
            menu.focus = Do::Bag;
            menu.key(Key::A, now);
            assert!(bag(&menu) == wanted && wanted != own);
            menu.key(Key::B, now);
            assert!(matches!(menu.page, Page::Home) && menu.focus == Do::Bag);
            let newest = menu.shelf.backups().into_iter().find(|backup| backup.name.contains("antes-dos-itens")).unwrap();
            assert_eq!(told(&newest.name).1, "Perfil 1, antes de mudar itens e Bells");
            menu.shelf.restore(&menu.profiles[0].clone(), &newest, now).unwrap();
            assert_eq!(menu.shelf.bag(&menu.profiles[0].clone(), 0).unwrap(), own);
        }
        // a broken save isn't played over
        std::fs::write(dir.join("garden_plus.dat"), b"x").unwrap();
        menu.home(Do::Play);
        assert_eq!(menu.key(Key::A, now), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
