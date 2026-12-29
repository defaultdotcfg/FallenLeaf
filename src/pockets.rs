//! keeps the player's pockets tidy in the title's own memory: bells picked up go to the wallet, fruit of a kind to its
//! basket, shells, fish and the like of a kind together too, and one tool of each kind to the end of the player's closet, from where left and right still take it in hand

/// where the title keeps the address of who's playing, and the four who may be
const PLAYER: u32 = 0xAB_014C;
/// where the title says its save lies. That's further on w/ mods that have bigger files, and by more w/ each of them
const SAVE: u32 = 0x95_CF94;
/// and where it is w/o any
pub const PLAIN: u32 = 0x31F2_7080;
/// the first of the four who live there, in the save
const FIRST: u32 = 0xA0;
const EACH: u32 = 0xA480;
/// from there: what's in hand, the pockets, the wallet and the closet
pub const HAND: u32 = 0x26;
const POCKETS: u32 = 0x6BD0;
const WALLET: u32 = 0x6F08;
const CLOSET: u32 = 0x92F0;
/// the closet's last six places are the belt's, any tool goes in any of them
pub const BELT: u32 = CLOSET + 174 * 4;

pub const EMPTY: u32 = 0x7FFE;
pub const SLOTS: usize = 16;
pub const KINDS: usize = 6;
pub const WALLET_MOST: u32 = 99_999;
/// frames everything has to stay as it is b4 it's touched, and those a tool takes to get in hand
const STILL: u32 = 20;
const TAKING: u32 = 60;
/// how long the title gets to answer a press
const ANSWER: u32 = 8;

pub type Pockets = [u32; SLOTS];
pub type Belt = [u32; KINDS];

/// what a bag of bells holds: hundreds up to 900, then thousands up to 99,000
pub fn bells(item: u32) -> Option<u32> {
    match item {
        0x20AC..=0x20B4 => Some((item - 0x20AB) * 100),
        0x20B5..=0x2117 => Some((item - 0x20B4) * 1000),
        _ => None,
    }
}

/// what goes together by its loose item, and how many there are. Fruit baskets are 23 further on, everything else only does
/// so once the title's changed for it (see stacks), and stays the item it is. The count above is one less than there are, but
/// one just caught has how long it is there
fn alike(item: u32, stacks: bool) -> Option<(u32, u32)> {
    match (item & 0xFFFF, item >> 16 & 0x3FFF) {
        // one left alone keeps a count that means nothing
        (id @ 0x2001..=0x2012, _) => Some((id, 1)),
        (id @ 0x2018..=0x2029, more @ 1..) => Some((id - 23, more + 1)),
        (id, more) if stacks && matches!(id, 0x208C..=0x2095 | 0x2098..=0x209D | 0x20A1..=0x20A6 | 0x228E..=0x22D5 | 0x22E1..=0x2328 | 0x232D..=0x234A | 0x3130..=0x3172) => Some((id, if more < MOST { more + 1 } else { 1 })),
        _ => None,
    }
}

/// as many as go together: fish are fewer, the player wants it so
const FISH_MOST: u32 = 10;
/// and of the rest once the title's changed for it
pub const MOST: u32 = 20;
fn most(kind: u32, stacks: Option<u32>) -> u32 {
    let most = stacks.unwrap_or(9);
    if matches!(kind, 0x22E1..=0x2328) { most.min(FISH_MOST) } else { most }
}

/// one of its kind, how many there are and how many could be: one for what doesn't go together
pub fn pile(item: u32) -> (u32, u32, u32) {
    alike(item, true).map_or((item, 1, 1), |(kind, count)| (kind, count, most(kind, Some(MOST))))
}

/// one fish or insect w/ how long it is, as it was caught
fn long(item: u32) -> bool {
    matches!(item & 0xFFFF, 0x228E..=0x22D5 | 0x22E1..=0x234A) && item >> 16 & 0x3FFF >= MOST
}

/// that many of a kind in one place
pub fn piled(kind: u32, count: u32) -> u32 {
    match count {
        0 => EMPTY,
        1 => kind,
        _ => (if kind <= 0x2012 { kind + 23 } else { kind }) | (count - 1) << 16,
    }
}

/// in the save: the museum's list has a byte for each fossil, fish, sea creature and insect, none till there's one
const MUSEUM: u32 = 0x6_AEB8;
pub fn shelf(item: u32) -> Option<u32> {
    match item {
        0x3130..=0x3172 => Some(MUSEUM + 0x448 + item - 0x3130),
        0x22E1..=0x2328 => Some(MUSEUM + 0x48B + item - 0x22E1),
        0x232D..=0x234A => Some(MUSEUM + 0x4D3 + item - 0x232D),
        0x228E..=0x22D5 => Some(MUSEUM + 0x4F1 + item - 0x228E),
        _ => None,
    }
}

/// axe, net, rod, shovel, watering can and slingshot, plain, silver or golden. The island's are only lent
pub fn tool(item: u32) -> Option<usize> {
    let from = (item & 0xFFFF).wrapping_sub(0x334C);
    (from < 24 && from % 4 != 0).then_some(from as usize / 4)
}

/// whether that one's better than the other of its kind: golden over silver over plain
pub fn better(item: u32, than: u32) -> bool {
    tool(item).is_some() && tool(item) == tool(than) && item & 0xFFFF > than & 0xFFFF
}

/// anything left and right take in hand
fn held_in_hand(item: u32) -> bool {
    (0x334C..0x33A0).contains(&(item & 0xFFFF))
}

/// what the belt takes: all of those but the lent ones, whoever lent them looks for them in the pockets. A full closet has
/// the player's things in its last places, those aren't touched
pub fn belongs(item: u32) -> bool {
    held_in_hand(item) && ((item & 0xFFFF) >= 0x3364 || tool(item).is_some())
}

/// the title keeps its numbers scrambled, w/ a sum
pub fn read_number(bytes: [u8; 8]) -> Option<u32> {
    let word = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    let add = u16::from_le_bytes([bytes[4], bytes[5]]) as u32;
    let sum = bytes[..4].iter().fold(0xBAu8, |sum, b| sum.wrapping_add(*b));
    (bytes[6] <= 28 && sum == bytes[7]).then(|| word.rotate_left(28 - bytes[6] as u32).wrapping_sub(add).wrapping_sub(0x8F18_7432))
}

pub fn write_number(value: u32, before: [u8; 8]) -> [u8; 8] {
    let add = u16::from_le_bytes([before[4], before[5]]) as u32;
    let word = value.wrapping_add(add).wrapping_add(0x8F18_7432).rotate_right(28 - before[6] as u32).to_le_bytes();
    let mut out = before;
    out[..4].copy_from_slice(&word);
    out[7] = word.iter().fold(0xBA, |sum: u8, b| sum.wrapping_add(*b));
    out
}

/// what's in `now` and wasn't in `then`, wherever it lies
fn added(now: &[u32], then: &[u32]) -> Vec<u32> {
    let mut then = then.to_vec();
    now.iter().copied().filter(|&item| item != EMPTY && match then.iter().position(|&t| t == item) {
        Some(at) => { then.swap_remove(at); false }
        None => true,
    }).collect()
}

/// bells picked up go to the wallet. What doesn't fit goes w/ any other bag into as few as there can be
fn put_bells(pockets: &mut Pockets, new: &[u32], wallet: u32) -> u32 {
    let gained: u32 = new.iter().filter_map(|&item| bells(item)).sum();
    if gained == 0 || wallet > WALLET_MOST {
        return wallet;
    }
    if wallet + gained <= WALLET_MOST {
        for item in new.iter().filter(|&&item| bells(item).is_some()) {
            // the last of them, an older one of the same stays where it is
            if let Some(at) = pockets.iter().rposition(|p| p == item) {
                pockets[at] = EMPTY;
            }
        }
        return wallet + gained;
    }
    let places: Vec<usize> = (0..SLOTS).filter(|&i| bells(pockets[i]).is_some()).collect();
    let total = wallet + places.iter().filter_map(|&i| bells(pockets[i])).sum::<u32>();
    let mut thousands = (total - WALLET_MOST).div_ceil(1000);
    if thousands.div_ceil(99) as usize > places.len() {
        return wallet;
    }
    let left = total - thousands * 1000;
    for at in places {
        let bag = thousands.min(99);
        pockets[at] = if bag > 0 { 0x20B4 + bag } else { EMPTY };
        thousands -= bag;
    }
    left
}

/// one that came in brings all of its kind together, as many to a place as the title takes: nine, or more once it's changed.
/// One the museum doesn't have yet stays loose, it takes no others
/// While there may be a contest what's caught stays as it is: how long it is is lost once it's put together
fn put_alike(pockets: &mut Pockets, new: &[u32], stacks: Option<u32>, contest: bool, mut wanted: impl FnMut(u32) -> bool) {
    let alike = |item| if contest && long(item) { None } else { alike(item, stacks.is_some()) };
    let mut kinds: Vec<u32> = new.iter().filter_map(|&item| alike(item)).map(|(kind, _)| kind).collect();
    kinds.sort();
    kinds.dedup();
    for kind in kinds {
        let places: Vec<usize> = (0..SLOTS).filter(|&i| alike(pockets[i]).is_some_and(|(k, _)| k == kind)).collect();
        let mut count: u32 = places.iter().filter_map(|&i| alike(pockets[i])).map(|(_, count)| count).sum();
        let mut single = places.len() > 1 && wanted(kind);
        // put together by hand there may be more in a place than go there
        if (count - single as u32).div_ceil(most(kind, stacks)) as usize + single as usize > places.len() {
            continue;
        }
        for at in places {
            let here = if std::mem::take(&mut single) { 1 } else { count.min(most(kind, stacks)) };
            // one that stays one keeps how long it is
            if here != 1 || alike(pockets[at]) != Some((kind, 1)) {
                pockets[at] = piled(kind, here);
            }
            count -= here;
        }
    }
}

/// more fish than go together, put so by hand: the rest to a place of their own while there is one
fn part(pockets: &mut Pockets) -> bool {
    let was = *pockets;
    while let (Some(full), Some(free)) = (pockets.iter().position(|&item| pile(item).0 >= 0x22E1 && pile(item).1 > pile(item).2), pockets.iter().position(|&item| item == EMPTY)) {
        let (kind, count, most) = pile(pockets[full]);
        (pockets[full], pockets[free]) = (piled(kind, most), piled(kind, count - most));
    }
    *pockets != was
}

/// a tool that came in goes to the belt when there's none of its kind there or in hand, and room besides the place of
/// what's in hand. A better one than there is changes places w/ it
fn put_tools(pockets: &mut Pockets, belt: &mut Belt, hand: u32, home: Option<usize>, new: &[u32]) {
    for &item in new {
        let Some(kind) = tool(item) else { continue };
        if tool(hand) == Some(kind) {
            continue;
        }
        let place = match belt.iter().position(|&there| tool(there) == Some(kind)) {
            Some(place) => Some(place).filter(|&place| better(item, belt[place])),
            None => std::iter::once(kind).chain(0..KINDS).find(|&place| belt[place] == EMPTY && home != Some(place)),
        };
        if let (Some(place), Some(at)) = (place, pockets.iter().rposition(|&p| p == item)) {
            std::mem::swap(&mut belt[place], &mut pockets[at]);
        }
    }
}

/// a place of the belt's, and after those one of the pockets
fn there<'a>(pockets: &'a mut Pockets, belt: &'a mut Belt, place: usize) -> &'a mut u32 {
    if place < KINDS { &mut belt[place] } else { &mut pockets[place - KINDS] }
}

/// where what's in hand goes back to: from where it was taken, or the first place there is for it
fn home(pockets: &Pockets, belt: &Belt, hand: u32, (last, from): (u32, usize)) -> Option<usize> {
    let empty = |&place: &usize| place < KINDS && belongs(hand) && belt[place] == EMPTY || (KINDS..KINDS + SLOTS).contains(&place) && pockets[place - KINDS] == EMPTY;
    if hand & 0xFFFF == EMPTY {
        return None;
    }
    let own = (last == hand).then_some(from);
    own.into_iter().chain(tool(hand)).chain(0..KINDS + SLOTS).find(empty)
}

/// where the next one after what's in hand is that way, the belt's places and then the pockets'. Each keeps its own, so all
/// of them come round. W/ nothing in hand it's the last one again
fn turned(pockets: &Pockets, belt: &Belt, hand: u32, (last, from): (u32, usize), right: bool) -> Option<usize> {
    let all: Vec<(usize, u32)> = belt.iter().copied().enumerate().filter(|&(_, item)| belongs(item))
        .chain(pockets.iter().copied().enumerate().filter(|&(_, item)| held_in_hand(item)).map(|(i, item)| (KINDS + i, item))).collect();
    let here = match () {
        _ if hand & 0xFFFF == EMPTY => {
            if let Some(&(at, _)) = all.iter().find(|&&one| one == (from, last)).or(all.iter().find(|&&(_, item)| item == last)) {
                return Some(at);
            }
            None
        }
        // (its place may have been filled since, it goes on from there even so)
        _ if last == hand => Some(from),
        _ => home(pockets, belt, hand, (last, from)),
    };
    let here = here.map_or(-1, |here| here as i32);
    // the same thing again would be no change to the title
    let others: Vec<usize> = all.into_iter().filter(|&(_, item)| item != hand).map(|(at, _)| at).collect();
    if right {
        others.iter().find(|&&at| at as i32 > here).or(others.first()).copied()
    } else {
        others.iter().rev().find(|&&at| (at as i32) < here).or(others.last()).copied()
    }
}

/// after the title changed what it saw: the tool it took leaves its place, the one it put away goes to its own, or to the
/// one that's just been left
fn put_back(pockets: &mut Pockets, belt: &mut Belt, change: &Change, now: &Pockets) -> bool {
    let (taken, put) = (added(&change.shown, now), added(now, &change.shown));
    if taken.len() > 1 || put.len() > 1 {
        return false;
    }
    let (mut pockets_after, mut belt_after) = (*pockets, *belt);
    let left = change.next.filter(|_| !taken.is_empty());
    if let Some(place) = left {
        *there(&mut pockets_after, &mut belt_after, place) = EMPTY;
    }
    for item in put {
        let own = if item == change.hand { change.home.or(left.filter(|&place| place >= KINDS || belongs(item))) } else { None };
        let Some(place) = own.or(pockets_after.iter().position(|&there| there == EMPTY).map(|at| KINDS + at)) else { return false };
        *there(&mut pockets_after, &mut belt_after, place) = item;
    }
    (*pockets, *belt) = (pockets_after, belt_after);
    true
}

/// what the second screen has on
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// the player's free to walk
    Free,
    /// a bag is open: what's moved now is moved by hand, and stays so
    Bag,
    Other,
}

/// what's asked for on one of the belt's places
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// back to the pockets
    Back,
    /// the first tool of the pockets goes there
    Take,
    Throw,
}

/// left, right and down as the title is to get them
pub type Pad = [bool; 3];

struct Change {
    real: Pockets,
    shown: Pockets,
    /// what was in hand and where it goes, and where what's shown is from
    hand: u32,
    home: Option<usize>,
    next: Option<usize>,
    ran: u32,
}

#[derive(Default)]
pub struct Keeper {
    /// the fishing and insect contests are on saturdays
    pub contest: bool,
    /// the belt's switched off, tools stay in the pockets
    pub loose: bool,
    who: u32,
    /// the pockets as they were left, none till they've been gone thru once
    known: Option<Pockets>,
    last: Pockets,
    still: u32,
    bag: bool,
    change: Option<Change>,
    /// frames till the tool's in hand
    taking: u32,
    before: Pad,
    /// the tool that was last taken in hand, and from which place
    held: (u32, usize),
    /// presses that are held back till they're let go
    kept: Pad,
}

fn words<const N: usize>(read: &mut impl FnMut(u32, &mut [u8]), at: u32) -> [u32; N] {
    let mut bytes = [0u8; 64];
    read(at, &mut bytes[..N * 4]);
    std::array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..][..4].try_into().unwrap()))
}

fn put(write: &mut impl FnMut(u32, &[u8]), at: u32, words: &[u32]) {
    write(at, &words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>());
}

/// where the title keeps its save right now, nothing while there's none
pub fn save(read: &mut impl FnMut(u32, &mut [u8])) -> Option<u32> {
    let [save] = words(read, SAVE);
    ((0x3000_0000..0x3800_0000).contains(&save) && save % 4 == 0).then_some(save)
}

/// whoever's playing, one of the town's own four
fn player(read: &mut impl FnMut(u32, &mut [u8])) -> Option<u32> {
    let ([who], first) = (words(read, PLAYER), save(read)? + FIRST);
    (who >= first && (who - first) % EACH == 0 && (who - first) / EACH < 4).then_some(who)
}

/// whether the museum has something of that place in its list, see shelf
pub fn has(read: &mut impl FnMut(u32, &mut [u8]), at: u32) -> bool {
    let mut has = [0u8];
    if let Some(save) = save(read) {
        read(save + at, &mut has);
    }
    has[0] != 0
}

impl Keeper {
    /// b4 each frame. `stacks` is the most that go together where the title's changed for it. The pad as the title is to get it comes back, and what was done, for the log
    pub fn step(&mut self, mut read: impl FnMut(u32, &mut [u8]), mut write: impl FnMut(u32, &[u8]), place: Place, pad: Pad, stacks: Option<u32>) -> (Pad, Option<String>) {
        let pressed: Pad = std::array::from_fn(|i| pad[i] && !self.before[i]);
        self.before = pad;
        self.kept = std::array::from_fn(|i| self.kept[i] && pad[i]);
        let Some(who) = player(&mut read) else {
            *self = Keeper { before: pad, contest: self.contest, loose: self.loose, ..Keeper::default() };
            return (pad, None);
        };
        if who != self.who {
            *self = Keeper { who, before: pad, contest: self.contest, loose: self.loose, ..Keeper::default() };
        }
        let mut pockets: Pockets = words(&mut read, who + POCKETS);
        if let Some(mut change) = self.change.take() {
            change.ran += 1;
            if pockets == change.shown {
                if change.ran < ANSWER {
                    self.change = Some(change);
                    return (pad, None);
                }
                // it had something better to do
                put(&mut write, who + POCKETS, &change.real);
                return (pad, None);
            }
            let (mut real, mut belt): (Pockets, Belt) = (change.real, words(&mut read, who + BELT));
            if put_back(&mut real, &mut belt, &change, &pockets) {
                put(&mut write, who + POCKETS, &real);
                put(&mut write, who + BELT, &belt);
                if let Some(next) = change.next {
                    self.held = (change.shown[0], next);
                } else if let Some(home) = change.home {
                    self.held = (change.hand, home);
                }
                (self.known, self.last, self.still, self.taking) = (Some(real), real, 0, TAKING);
                return (pad, None);
            }
            // never seen: what the title put in its pockets is kept, nothing's to be lost
            let lost = added(&pockets, &change.shown);
            for item in lost {
                if let Some(place) = real.iter_mut().find(|place| **place == EMPTY) {
                    *place = item;
                }
            }
            put(&mut write, who + POCKETS, &real);
            self.still = 0;
            return (pad, Some("bolsos: troca inesperada".into()));
        }
        self.taking = self.taking.saturating_sub(1);
        self.still = if pockets == self.last && place == Place::Free { self.still.saturating_add(1) } else { 0 };
        self.last = pockets;
        match place {
            Place::Bag => self.bag = true,
            Place::Free => {}
            Place::Other => return (pad, None),
        }
        if self.bag {
            // the first time everything's gone thru even so
            if self.known.is_some() {
                self.known = Some(pockets);
            }
            self.bag = place == Place::Bag;
        }
        if place != Place::Free {
            return (pad, None);
        }
        let quiet = pad.iter().enumerate().map(|(i, &on)| on && !self.kept[i]).collect::<Vec<_>>();
        let quiet: Pad = [quiet[0], quiet[1], quiet[2]];
        let [hand] = words::<1>(&mut read, who + HAND);
        if self.taking > 0 {
            // a second press now would find the hand as it was
            self.kept = std::array::from_fn(|i| self.kept[i] || pressed[i]);
            return (std::array::from_fn(|i| quiet[i] && !self.kept[i]), None);
        }
        let mut belt: Belt = words(&mut read, who + BELT);
        if self.still >= STILL {
            let new = added(&pockets, &self.known.unwrap_or([EMPTY; SLOTS]));
            if new.is_empty() {
                if stacks.is_some() && part(&mut pockets) {
                    put(&mut write, who + POCKETS, &pockets);
                    self.last = pockets;
                }
                self.known = Some(pockets);
            } else {
                let (was, belt_was) = (pockets, belt);
                let mut scrambled = [0u8; 8];
                read(who + WALLET, &mut scrambled);
                let wallet = read_number(scrambled);
                let after = wallet.map(|wallet| put_bells(&mut pockets, &new, wallet));
                put_alike(&mut pockets, &new, stacks, self.contest, |item| shelf(item).is_some_and(|at| !has(&mut read, at)));
                if !self.loose {
                    put_tools(&mut pockets, &mut belt, hand, home(&was, &belt_was, hand, self.held).filter(|&home| home < KINDS), &new);
                }
                if after != wallet {
                    write(who + WALLET, &write_number(after.unwrap(), scrambled));
                }
                if pockets != was {
                    put(&mut write, who + POCKETS, &pockets);
                }
                if belt != belt_was {
                    put(&mut write, who + BELT, &belt);
                }
                (self.known, self.last) = (Some(pockets), pockets);
                let told = (pockets != was).then(|| format!("bolsos: {} itens guardados, carteira {:?} para {:?}", added(&was, &pockets).len(), wallet.unwrap_or(0), after.unwrap_or(0)));
                return (quiet, told);
            }
        }
        // one tool for another, or back to its place: the title only gets to see that one
        if pressed.contains(&true) && pad.iter().filter(|&&on| on).count() == 1 {
            let home = home(&pockets, &belt, hand, self.held);
            let next = if pressed[2] { None } else { turned(&pockets, &belt, hand, self.held, pressed[1]) };
            // w/o a place of its own it takes the other's
            let fits = match next {
                Some(next) => hand & 0xFFFF == EMPTY || home.is_some() || next >= KINDS || belongs(hand),
                None => pressed[2] && home.is_some(),
            };
            if fits {
                // everywhere: it goes on from the place of its last change, one elsewhere may not be found
                let shown = [next.map_or(EMPTY, |next| *there(&mut pockets, &mut belt, next)); SLOTS];
                put(&mut write, who + POCKETS, &shown);
                self.change = Some(Change { real: pockets, shown, hand, home, next, ran: 0 });
            }
        }
        (quiet, None)
    }

    /// the belt of whoever's playing, and what's in hand
    pub fn belt(mut read: impl FnMut(u32, &mut [u8])) -> (Belt, u32) {
        let [who] = words::<1>(&mut read, PLAYER);
        let [hand] = words(&mut read, who + HAND);
        (words(&mut read, who + BELT), hand)
    }

    /// while the pockets are open: something done to one of the belt's places. What to say when it can't be
    pub fn rearrange(mut read: impl FnMut(u32, &mut [u8]), mut write: impl FnMut(u32, &[u8]), place: usize, ask: Ask) -> Result<(), &'static str> {
        const NOT_NOW: &str = "Não dá para mexer no cinto agora.";
        let who = player(&mut read).ok_or(NOT_NOW)?;
        let (mut pockets, mut belt): (Pockets, Belt) = (words(&mut read, who + POCKETS), words(&mut read, who + BELT));
        // what the title keeps hold of for a favour stays
        let mut held = [0u8; SLOTS];
        read(who + POCKETS + 4 * SLOTS as u32, &mut held);
        let other = match ask {
            Ask::Back | Ask::Throw if !belongs(belt[place]) => return Err(NOT_NOW),
            Ask::Take if belt[place] != EMPTY => return Err(NOT_NOW),
            Ask::Throw => {
                belt[place] = EMPTY;
                put(&mut write, who + BELT, &belt);
                return Ok(());
            }
            Ask::Back => (0..SLOTS).find(|&at| pockets[at] == EMPTY).ok_or("Os bolsos estão cheios."),
            Ask::Take => (0..SLOTS).find(|&at| held[at] == 0 && belongs(pockets[at])).ok_or("Não há ferramenta nos bolsos."),
        };
        let at = other?;
        std::mem::swap(&mut belt[place], &mut pockets[at]);
        put(&mut write, who + POCKETS, &pockets);
        put(&mut write, who + BELT, &belt);
        Ok(())
    }

    /// the pockets of whoever's playing, as they are
    pub fn pockets(mut read: impl FnMut(u32, &mut [u8])) -> Pockets {
        let [who] = words::<1>(&mut read, PLAYER);
        words(&mut read, who + POCKETS)
    }

    /// whether the title sees other pockets than there are: nothing else is to be pressed
    pub fn changing(&self) -> bool {
        self.change.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a town w/ mods on, further on than w/o
    const HERE: u32 = PLAIN + 0x1680;
    const FIRST: u32 = HERE + super::FIRST;

    fn with(items: &[u32]) -> Pockets {
        std::array::from_fn(|i| items.get(i).copied().unwrap_or(EMPTY))
    }

    #[test]
    fn the_wallet_reads_and_writes() {
        // as the title had it at 3,200
        let some = write_number(3200, [0, 0, 0, 0, 0x34, 0x12, 12, 0]);
        assert_eq!(read_number(some), Some(3200));
        for value in [0, 1, 99_999, 12_345] {
            assert_eq!(read_number(write_number(value, some)), Some(value));
        }
        let mut wrong = some;
        wrong[1] ^= 4;
        assert_eq!(read_number(wrong), None);
    }

    fn worth(pockets: &Pockets) -> u32 {
        pockets.iter().filter_map(|&i| bells(i)).sum()
    }

    #[test]
    fn bells_go_to_the_wallet_and_none_are_lost() {
        let mut pockets = with(&[0x2002, 0x20AC, 0x20B5]);
        assert_eq!(put_bells(&mut pockets, &[0x20AC, 0x20B5], 3200), 4300);
        assert_eq!(pockets, with(&[0x2002]));
        // over the most it holds: one bag
        let mut pockets = with(&[0x20B5, 0x2002, 0x20B6, 0x20AC]);
        assert_eq!(put_bells(&mut pockets, &[0x20AC], 99_950), 99_050);
        assert_eq!(pockets, with(&[0x20B4 + 4, 0x2002]));
        for wallet in [0, 500, 50_000, 99_000, 99_900, 99_999] {
            for new in [vec![0x20AC], vec![0x2117, 0x2117], vec![0x20B4; 9], vec![0x20BE, 0x20AD, 0x2117]] {
                let mut pockets = with(&[&new[..], &[0x2002, 0x2117, 0x20B5]].concat());
                let before = wallet + worth(&pockets);
                let after = put_bells(&mut pockets, &new, wallet);
                assert!(after <= WALLET_MOST);
                assert_eq!(after + worth(&pockets), before, "{wallet} {new:x?}");
                assert!(pockets.contains(&0x2002));
            }
        }
    }

    #[test]
    fn fruit_fills_baskets() {
        let mut pockets = with(&[0x2002, 0x2001, 0x2002, 0x7_2019, 0x3359]);
        put_alike(&mut pockets, &[0x2002], None, false, |_| false);
        assert_eq!(pockets, with(&[0x8_2019, 0x2001, 0x2002, EMPTY, 0x3359]));
        // perfect ones apart, and one alone stays loose
        let mut pockets = with(&[0x2002, 0x200F, 0x200F]);
        put_alike(&mut pockets, &[0x2002, 0x200F], None, false, |_| false);
        assert_eq!(pockets, with(&[0x2002, 0x1_2026]));
    }

    #[test]
    fn how_long_a_fish_is_is_no_count() {
        // a sea bass of 786 mm came in, another one lies there
        let caught = 0x312_2316;
        assert_eq!(pile(caught), (0x2316, 1, 10));
        let mut pockets = with(&[0x202A, 0x2316, caught]);
        assert!(!part(&mut pockets));
        put_alike(&mut pockets, &[caught], Some(MOST), true, |_| false);
        assert_eq!(pockets, with(&[0x202A, 0x2316, caught]));
        put_alike(&mut pockets, &[caught], Some(MOST), false, |_| false);
        assert_eq!(pockets, with(&[0x202A, 0x1_2316]));
        // the first of its kind there keeps how long it is
        let mut pockets = with(&[caught]);
        put_alike(&mut pockets, &[caught], Some(MOST), false, |_| false);
        assert_eq!(pockets, with(&[caught]));
        // the shortest there can be and the most there can be
        assert_eq!((pile(0x14_2304).1, pile(0x13_2091).1), (1, 20));
    }

    #[test]
    fn shells_and_fish_go_together_once_the_title_takes_them() {
        let start = with(&[0x2094, 0x22E3, 0x2094, 0x22E3, 0x22E3, 0x202A, 0x202A, 0x3135, 0x3141, 0x5_2002, 0x2002]);
        let new = start.to_vec();
        let mut pockets = start;
        put_alike(&mut pockets, &new, None, false, |_| true);
        assert_eq!(pockets[..9], start[..9]);
        let mut pockets = start;
        // carp's still wanted; what's not known yet and what there's one of stays
        put_alike(&mut pockets, &new, Some(20), false, |item| item == 0x22E3);
        assert_eq!(pockets, with(&[0x1_2094, 0x22E3, EMPTY, 0x1_22E3, EMPTY, 0x202A, 0x202A, 0x3135, 0x3141, 0x1_2019]));
        let mut pockets = with(&[0x12_2094, 0x2094, 0x2094, 0x2094]);
        put_alike(&mut pockets, &[0x2094], Some(20), false, |_| false);
        assert_eq!(pockets, with(&[0x13_2094, 0x1_2094]));
        let mut pockets = with(&[0x8_22E3, 0x22E3, 0x22E3]);
        put_alike(&mut pockets, &[0x22E3], Some(20), false, |_| false);
        assert_eq!(pockets, with(&[0x9_22E3, 0x22E3]));
        for n in 2..60u32 {
            let mut pockets: Pockets = std::array::from_fn(|i| if i < 4 { match (n + i as u32) / 4 { 0 => EMPTY, c => 0x2094 | (c - 1) << 16 } } else { EMPTY });
            let new = pockets.to_vec();
            for wanted in [true, false] {
                put_alike(&mut pockets, &new, Some(20), false, |_| wanted);
                assert_eq!(pockets.iter().filter_map(|&i| alike(i, true)).map(|(_, c)| c).sum::<u32>(), n);
            }
        }
    }

    #[test]
    fn too_many_fish_are_parted_while_theres_room() {
        let mut pockets = [EMPTY; SLOTS];
        (pockets[0], pockets[3], pockets[4]) = (0x13_22E3, 0x13_2094, 0x13_2019);
        assert!(part(&mut pockets) && !part(&mut pockets));
        assert_eq!(pockets[..5], [0x9_22E3, 0x9_22E3, EMPTY, 0x13_2094, 0x13_2019]);
        let mut full = [0x208C; SLOTS];
        full[9] = 0xF_22E3;
        assert!(!part(&mut full));
    }

    #[test]
    fn lent_tools_and_doubles_stay() {
        let mut belt = [EMPTY; KINDS];
        let mut pockets = with(&[0x3358, 0x3359, 0x335A, 0x334D]);
        put_tools(&mut pockets, &mut belt, 0x334E, None, &[0x3358, 0x3359, 0x335A, 0x334D]);
        assert_eq!(pockets, with(&[0x3358, EMPTY, 0x3359, 0x334D]));
        assert_eq!(belt, [EMPTY, EMPTY, EMPTY, 0x335A, EMPTY, EMPTY]);
        // another kind's in its place: the first free one, but not that of what's in hand
        let (mut pockets, mut crowded) = (with(&[0x3351]), [EMPTY, 0x334D, EMPTY, EMPTY, EMPTY, EMPTY]);
        put_tools(&mut pockets, &mut crowded, 0x3357, Some(0), &[0x3351]);
        assert_eq!((pockets, crowded), (with(&[]), [EMPTY, 0x334D, 0x3351, EMPTY, EMPTY, EMPTY]));
        // the better one takes the place, the same and lesser ones stay, one whose place isn't free gets another. What isn't a tool there isn't touched
        belt[0] = 0x2500;
        let mut pockets = with(&[0x335B, 0x3359, 0x334F]);
        put_tools(&mut pockets, &mut belt, EMPTY, None, &[0x335B, 0x3359, 0x334F]);
        assert_eq!((pockets, belt), (with(&[0x335A, 0x3359]), [0x2500, 0x334F, EMPTY, 0x335B, EMPTY, EMPTY]));
    }

    #[test]
    fn w_o_the_belt_tools_stay() {
        let mut title = Title::new(with(&[0x334F, 0x3359]), [EMPTY; KINDS]);
        let mut keeper = Keeper { loose: true, ..Keeper::default() };
        for _ in 0..60 { title.frame(&mut keeper, Place::Free, [false; 3]); }
        assert_eq!([title.word(FIRST + POCKETS), title.word(FIRST + POCKETS + 4), title.word(FIRST + BELT)], [0x334F, 0x3359, EMPTY]);
    }

    #[test]
    fn left_and_right_go_thru_every_tool() {
        let belt = [0x334D, EMPTY, 0x3355, 0x3359, EMPTY, EMPTY];
        let pockets = with(&[0x2300, 0x3366]);
        let go = |hand, held, right| turned(&pockets, &belt, hand, held, right).unwrap();
        const NO: (u32, usize) = (EMPTY, 0);
        assert_eq!([go(EMPTY, NO, true), go(EMPTY, NO, false), go(0x3361, NO, true), go(0x3361, NO, false)], [0, 7, 7, 3]);
        // from its own place, filled again or not
        assert_eq!([go(0x3363, (0x3363, 1), true), go(0x3363, (0x3363, 1), false), go(0x3363, (0x3363, 2), true)], [2, 0, 3]);
        // down and once more, wherever it lies now
        assert_eq!([go(EMPTY, (0x3355, 2), false), go(EMPTY, (0x3355, 9), true)], [2; 2]);
        // a full closet's shirt never goes in hand
        let shirts = [0x2500, 0x2501, 0x3355, 0x2502, 0x2503, 0x2504];
        assert_eq!([true, false].map(|right| turned(&pockets, &shirts, 0x3355, NO, right)), [Some(7); 2]);
        assert_eq!(turned(&with(&[0x2300]), &[EMPTY; KINDS], EMPTY, (0x3355, 0), false), None);
        // the same as in hand is passed over
        assert_eq!(turned(&with(&[0x3355]), &[0x3355, EMPTY, EMPTY, EMPTY, EMPTY, EMPTY], 0x3355, NO, true), None);
    }

    #[test]
    fn doubles_and_toys_all_come_round() {
        // as somebody had them: a golden one of each twice, a toy hammer and a megaphone
        let pockets = with(&[0x3353, 0x3363, 0x3359, 0x20A6, 0x20D3, EMPTY, 0x334F, EMPTY, 0x3357, EMPTY, 0x3365, 0x3366, 0x335F, EMPTY, 0x3363]);
        for (belt, kinds) in [([0x334F, 0x3353, EMPTY, 0x335B, 0x335F, 0x3363], 9), ([EMPTY; KINDS], 8), ([0x3355, 0x3355, 0x3356, 0x3357, 0x3365, 0x3366], 10)] {
            for (press, loose) in [([false, true, false], true), ([true, false, false], true), ([false, true, false], false)] {
                let mut title = Title::new(pockets, belt);
                title.set(FIRST + HAND, 0x3357);
                let mut keeper = Keeper { loose, ..Keeper::default() };
                for _ in 0..60 { title.frame(&mut keeper, Place::Free, [false; 3]); }
                let (all, mut hands) = (title.all(), std::collections::BTreeMap::new());
                for _ in 0..44 {
                    for n in 0..80 { title.frame(&mut keeper, Place::Free, press.map(|on| on && n < 6)); }
                    assert_eq!(title.all(), all);
                    *hands.entry(title.word(FIRST + HAND)).or_insert(0) += 1;
                }
                assert_eq!(hands.len(), kinds, "{belt:x?} {press:?} {hands:x?}");
                assert!(hands.values().all(|&times| times >= 2), "{hands:x?}");
            }
        }
    }

    #[test]
    fn the_belt_is_rearranged_w_the_pockets_open() {
        let mut title = Title::new(with(&[0x2300, 0x3365, 0x3358]), [0x334D, EMPTY, 0x2500, EMPTY, EMPTY, EMPTY]);
        title.memory.insert(FIRST + POCKETS + 64 + 1, 4);
        let ask = |title: &mut Title, place, ask| {
            let shared = std::cell::RefCell::new(title);
            let done = Keeper::rearrange(|at, out| out.iter_mut().enumerate().for_each(|(i, b)| *b = *shared.borrow().memory.get(&(at + i as u32)).unwrap_or(&0)), |at, bytes| bytes.iter().enumerate().for_each(|(i, b)| { shared.borrow_mut().memory.insert(at + i as u32, *b); }), place, ask);
            done.is_ok()
        };
        let belt = |title: &Title| std::array::from_fn::<u32, KINDS, _>(|i| title.word(FIRST + BELT + i as u32 * 4));
        // the title keeps hold of the one, the other's lent, and a closet's shirt is nobody's to throw away
        assert!(!ask(&mut title, 1, Ask::Take) && !ask(&mut title, 2, Ask::Back) && !ask(&mut title, 2, Ask::Throw) && !ask(&mut title, 1, Ask::Back));
        title.memory.insert(FIRST + POCKETS + 64 + 1, 0);
        assert!(!ask(&mut title, 0, Ask::Take) && ask(&mut title, 1, Ask::Take));
        assert_eq!((belt(&title), title.word(FIRST + POCKETS + 4)), ([0x334D, 0x3365, 0x2500, EMPTY, EMPTY, EMPTY], EMPTY));
        assert!(ask(&mut title, 0, Ask::Back));
        assert_eq!((belt(&title)[0], title.word(FIRST + POCKETS + 4)), (EMPTY, 0x334D));
        // and it stays in the pockets
        let mut keeper = Keeper { known: Some(with(&[0x2300, 0x3365, 0x3358])), ..Keeper::default() };
        keeper.who = FIRST;
        for _ in 0..30 { title.frame(&mut keeper, Place::Bag, [false; 3]); }
        for _ in 0..90 { title.frame(&mut keeper, Place::Free, [false; 3]); }
        assert_eq!((belt(&title)[0], title.word(FIRST + POCKETS + 4)), (EMPTY, 0x334D));
        assert!(ask(&mut title, 1, Ask::Throw) && belt(&title)[1] == EMPTY);
    }

    #[test]
    fn a_tool_goes_back_to_where_it_was() {
        let belt = [0x3365, 0x3359, 0x334D, 0x3366, EMPTY, EMPTY];
        let mut title = Title::new(with(&[0x2300, 0x3358]), belt);
        let mut keeper = Keeper::default();
        let press = |title: &mut Title, keeper: &mut Keeper, pad: Pad| (0..80).for_each(|n| title.frame(keeper, Place::Free, pad.map(|on| on && n < 6)));
        press(&mut title, &mut keeper, [false; 3]);
        let mut seen = Vec::new();
        for _ in 0..6 {
            press(&mut title, &mut keeper, [false, true, false]);
            seen.push(title.word(FIRST + HAND));
            press(&mut title, &mut keeper, [false, false, true]);
            assert_eq!((title.word(FIRST + HAND), std::array::from_fn(|i| title.word(FIRST + BELT + i as u32 * 4))), (EMPTY, belt));
            // the lent one's never of the belt
            assert_eq!(title.word(FIRST + POCKETS + 4), 0x3358);
            press(&mut title, &mut keeper, [false, true, false]);
        }
        assert_eq!(seen, [0x3365, 0x3359, 0x334D, 0x3366, 0x3358, 0x3365]);
    }

    /// a stand-in for the title: memory, and its own way to change tools
    struct Title {
        memory: std::collections::BTreeMap<u32, u8>,
        hand_next: Option<(u32, u32)>,
    }

    impl Title {
        fn word(&self, at: u32) -> u32 {
            u32::from_le_bytes(std::array::from_fn(|i| *self.memory.get(&(at + i as u32)).unwrap_or(&0)))
        }
        fn set(&mut self, at: u32, word: u32) {
            word.to_le_bytes().iter().enumerate().for_each(|(i, b)| { self.memory.insert(at + i as u32, *b); });
        }
        fn new(pockets: Pockets, belt: Belt) -> Title {
            let mut made = Title { memory: Default::default(), hand_next: None };
            made.set(SAVE, HERE);
            made.set(PLAYER, FIRST);
            made.set(FIRST + HAND, EMPTY);
            pockets.iter().enumerate().for_each(|(i, &p)| made.set(FIRST + POCKETS + i as u32 * 4, p));
            belt.iter().enumerate().for_each(|(i, &p)| made.set(FIRST + BELT + i as u32 * 4, p));
            write_number(1000, [0, 0, 0, 0, 1, 2, 5, 0]).iter().enumerate().for_each(|(i, b)| { made.memory.insert(FIRST + WALLET + i as u32, *b); });
            made
        }
        fn frame(&mut self, keeper: &mut Keeper, place: Place, pad: Pad) {
            let shared = std::cell::RefCell::new(&mut *self);
            let (pad, _) = keeper.step(
                |at, out| out.iter_mut().enumerate().for_each(|(i, b)| *b = *shared.borrow().memory.get(&(at + i as u32)).unwrap_or(&0)),
                |at, bytes| bytes.iter().enumerate().for_each(|(i, b)| { shared.borrow_mut().memory.insert(at + i as u32, *b); }),
                place, pad, None);
            drop(shared);
            if let Some((left, item)) = self.hand_next.take() {
                if left == 0 { self.set(FIRST + HAND, item) } else { self.hand_next = Some((left - 1, item)) }
                return;
            }
            let slots: Vec<u32> = (0..16).map(|i| FIRST + POCKETS + i * 4).collect();
            let hand = self.word(FIRST + HAND);
            if pad[0] || pad[1] {
                let mut order = slots.clone();
                if pad[0] { order.reverse(); }
                if let Some(at) = order.into_iter().find(|&at| held_in_hand(self.word(at))) {
                    let item = self.word(at);
                    self.set(at, hand);
                    self.hand_next = Some((30, item));
                }
            } else if pad[2] && hand != EMPTY {
                if let Some(&at) = slots.iter().find(|&&at| self.word(at) == EMPTY) {
                    self.set(at, hand);
                    self.hand_next = Some((30, EMPTY));
                }
            }
        }
        fn all(&self) -> Vec<u32> {
            let mut all: Vec<u32> = (0..16).map(|i| POCKETS + i * 4).chain((0..6).map(|i| BELT + i * 4)).chain([HAND]).map(|at| self.word(FIRST + at)).filter(|&i| i != EMPTY).collect();
            all.sort();
            all
        }
    }

    #[test]
    fn full_pockets_still_change_tools_and_nothing_is_lost() {
        let mut title = Title::new(with(&[0x2300; 16]), [0x334D, 0x3351, 0x3355, 0x3359, 0x335D, 0x3361]);
        let mut keeper = Keeper::default();
        let all = title.all();
        let mut hands = std::collections::BTreeSet::new();
        for n in 0..4000u32 {
            let press = n % 80 < 6;
            let way = (n / 80).wrapping_mul(0x9E37_79B1) >> 28;
            title.frame(&mut keeper, Place::Free, [press && way < 7, press && (7..13).contains(&way), press && way >= 13]);
            if n % 80 == 79 {
                assert_eq!(title.all(), all, "{n}");
                assert_eq!((0..16).filter(|i| title.word(FIRST + POCKETS + i * 4) == 0x2300).count(), 16);
                hands.insert(title.word(FIRST + HAND));
            }
        }
        assert_eq!(hands.len(), 7, "{hands:x?}");
    }

    #[test]
    fn what_comes_in_walking_is_put_away_and_what_a_menu_left_stays() {
        let mut title = Title::new(with(&[0x2300]), [EMPTY; KINDS]);
        let mut keeper = Keeper::default();
        let run = |title: &mut Title, keeper: &mut Keeper, place, frames| (0..frames).for_each(|_| title.frame(keeper, place, [false; 3]));
        run(&mut title, &mut keeper, Place::Free, 40);
        let wallet = |title: &Title| read_number(std::array::from_fn(|i| title.memory[&(FIRST + WALLET + i as u32)])).unwrap();
        // picked up
        title.set(FIRST + POCKETS + 4, 0x20AC);
        title.set(FIRST + POCKETS + 8, 0x3359);
        run(&mut title, &mut keeper, Place::Free, 40);
        assert_eq!((wallet(&title), title.word(FIRST + POCKETS + 4), title.word(FIRST + BELT + 12)), (1100, EMPTY, 0x3359));
        // taken out of the wallet by hand
        run(&mut title, &mut keeper, Place::Bag, 20);
        title.set(FIRST + POCKETS + 4, 0x20B5);
        run(&mut title, &mut keeper, Place::Bag, 3);
        title.set(FIRST + POCKETS + 8, 0x334D);
        run(&mut title, &mut keeper, Place::Other, 9);
        run(&mut title, &mut keeper, Place::Free, 60);
        assert_eq!((wallet(&title), title.word(FIRST + POCKETS + 4), title.word(FIRST + POCKETS + 8)), (1100, 0x20B5, 0x334D));
        // given in a talk
        run(&mut title, &mut keeper, Place::Other, 20);
        title.set(FIRST + POCKETS + 12, 0x3355);
        run(&mut title, &mut keeper, Place::Other, 60);
        run(&mut title, &mut keeper, Place::Free, 40);
        assert_eq!((title.word(FIRST + POCKETS + 12), title.word(FIRST + BELT + 8)), (EMPTY, 0x3355));
    }
}
