//! the title's save file: who lives there and what they look like. Only the five bytes of a resident's looks and whether
//! it's a man or a woman are ever written, what they wear as long as it's a piece everybody starts
//! with, and the sums over them made again

use crate::pockets::{belongs, read_number, write_number, Belt, Pockets, BELT, EMPTY, HAND, SLOTS, WALLET_MOST};

/// Welcome amiibo's garden_plus.dat
pub const SIZE: usize = 0x89B00;
pub const FILE: &str = "garden_plus.dat";
const RESIDENTS: usize = 4;
const FIRST: usize = 0xA0;
const EACH: usize = 0xA480;
/// a resident's first part, its sum in front of it
const PART: usize = 0x6B84;
const LOOKS: usize = 4;
const BIRTHDAY: usize = 0x55D4;
const NAME: usize = 0x55A8;
const WALLET: usize = 0x6F08;
const BANK: usize = 0x6B8C;
const PLAYED: usize = 0x6BB0;
/// who somebody is, kept by all that's theirs too (designs, the mayor's office): a number, the name, 1 for a woman, the
/// town's number and its name
const WHO: usize = 0x55A6;
const WHO_SIZE: usize = 0x2A;
const WHO_WOMAN: usize = 0x14;
const TOWN: usize = 0x55BE;
/// where the save's other sums are, and how much each is over
const SUMS: [(usize, usize); 7] = [(0x80, 0x1C), (0x292A0, 0x22BC8), (0x4BE80, 0x44B8), (0x53424, 0x1E4D8), (0x71900, 0x20), (0x71924, 0xBE4), (0x73954, 0x16188)];

/// CRC-32C, the title's sums
fn sum(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let (mut table, mut n) = ([0u32; 256], 0);
        while n < 256 {
            let (mut crc, mut bit) = (n as u32, 0);
            while bit < 8 {
                crc = if crc & 1 != 0 { crc >> 1 ^ 0x82F6_3B78 } else { crc >> 1 };
                bit += 1;
            }
            table[n] = crc;
            n += 1;
        }
        table
    };
    !bytes.iter().fold(!0, |crc, &byte| crc >> 8 ^ TABLE[(crc as u8 ^ byte) as usize])
}

/// each sum's place and how much after it it's over
fn sums() -> impl Iterator<Item = (usize, usize)> {
    let residents = (0..RESIDENTS).flat_map(|n| [(FIRST + EACH * n, PART), (FIRST + EACH * n + PART + 4, 0x38F4)]);
    SUMS.into_iter().chain(residents)
}

/// has the sums right for what's in it now
pub fn seal(save: &mut [u8]) {
    for (at, size) in sums() {
        let sum = sum(&save[at + 4..at + 4 + size]);
        save[at..at + 4].copy_from_slice(&sum.to_le_bytes());
    }
}

/// hair, its colour, face, the eyes' colour, tan
pub type Looks = [u8; 5];
/// how many of each there are
pub const KINDS: Looks = [34, 16, 12, 6, 16];

/// what the title may dress somebody new in, its own tables: tops for either half of the year and either sex, socks, shoes
const TOPS: [u16; 48] = [0x24d8, 0x24a5, 0x2498, 0x24a6, 0x24af, 0x24ad, 0x24c9, 0x2592, 0x2526, 0x24e2, 0x249e, 0x2539, 0x24d9, 0x25f0, 0x2618, 0x25fb, 0x24b4, 0x25f4, 0x2626, 0x2619, 0x261c, 0x25f9, 0x2625, 0x2622, 0x261f, 0x250d, 0x2517, 0x2608, 0x2510, 0x2611, 0x25f3, 0x250f, 0x2620, 0x2601, 0x2627, 0x2516, 0x24da, 0x24a1, 0x24b0, 0x24fb, 0x24b3, 0x24e9, 0x24d2, 0x24f3, 0x24e0, 0x24ed, 0x24fa, 0x24cd];
const SOCKS: [u16; 3] = [0x2798, 0x2778, 0x2786];
const SHOES: [u16; 6] = [0x27d1, 0x27d4, 0x279f, 0x27da, 0x27ce, 0x27a1];
pub const STARTERS: [&[u16]; 3] = [&TOPS, &SOCKS, &SHOES];
/// where they're worn, an item is its number and two bytes of nothing
const WORN: [usize; 3] = [0x12, 0x1E, 0x22];
/// a piece of the resident's own, got in the title: never touched
pub const OWN: u8 = 255;
/// which of the starters are worn
pub type Clothes = [u8; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resident {
    /// its place in the save
    pub index: usize,
    pub name: String,
    pub town: String,
    pub woman: bool,
    pub looks: Looks,
    pub clothes: Clothes,
    /// day and month
    pub birthday: (u8, u8),
    /// in the wallet and in the bank
    pub bells: u32,
    /// how long it was played, in seconds
    pub played: u32,
}

/// where the pockets are, and a byte for each that says the title keeps hold of what's there
const POCKETS: usize = 0x6BD0;
const HELD: usize = 0x6C10;
pub const BANK_MOST: u32 = 999_999_999;

/// what a resident has on them, and their bells
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bag {
    pub slots: Pockets,
    pub held: [bool; SLOTS],
    /// the tools left and right take, in the closet's last places, and what's in hand
    pub belt: Belt,
    pub hand: u32,
    pub wallet: u32,
    pub bank: u32,
}

pub struct Save(Vec<u8>);

impl Save {
    pub fn read(bytes: Vec<u8>) -> Result<Save, String> {
        if bytes.len() != SIZE {
            return Err(crate::words::tf("o save tem {0} bytes, o esperado é {1}", &[&bytes.len(), &SIZE]));
        }
        let save = Save(bytes);
        match sums().find(|&(at, size)| !save.good(at, size)) {
            Some((at, _)) => Err(crate::words::tf("o save não confere em {0}", &[&format!("{at:#x}")])),
            None => Ok(save),
        }
    }

    fn good(&self, at: usize, size: usize) -> bool {
        self.0[at..at + 4] == sum(&self.0[at + 4..at + 4 + size]).to_le_bytes()
    }

    fn text(&self, at: usize) -> String {
        let units: Vec<u16> = self.0[at..at + 18].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
        String::from_utf16_lossy(&units)
    }

    /// a number the title keeps mixed up; nothing when its check is wrong
    fn hidden(&self, at: usize) -> u32 {
        let bytes: [u8; 8] = self.0[at..at + 8].try_into().unwrap();
        let mixed = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let more = u16::from_le_bytes([bytes[4], bytes[5]]) as u32;
        if bytes[..4].iter().fold(0xBAu8, |sum, &byte| sum.wrapping_add(byte)) != bytes[7] {
            return 0;
        }
        let left = 0x1Cu8.wrapping_sub(bytes[6]) as u32;
        let right = 0x20u32.wrapping_sub(left);
        let turned = if left < 0x20 { (mixed << left).wrapping_add(mixed.checked_shr(right).unwrap_or(0)) } else { mixed.checked_shl(right).unwrap_or(0) };
        turned.wrapping_sub(more.wrapping_add(0x8F18_7432))
    }

    fn clothes(&self, resident: usize) -> Clothes {
        std::array::from_fn(|n| {
            let worn = &self.0[resident + WORN[n]..][..4];
            STARTERS[n].iter().position(|piece| worn[..2] == piece.to_le_bytes() && worn[2..] == [0, 0]).map_or(OWN, |at| at as u8)
        })
    }

    pub fn residents(&self) -> Vec<Resident> {
        (0..RESIDENTS)
            .filter_map(|index| {
                let at = FIRST + EACH * index;
                let name = self.text(at + NAME);
                (!name.is_empty()).then(|| Resident {
                    index,
                    name,
                    town: self.text(at + TOWN),
                    woman: self.0[at + WHO + WHO_WOMAN] == 1,
                    looks: self.0[at + LOOKS..at + LOOKS + 5].try_into().unwrap(),
                    clothes: self.clothes(at),
                    birthday: (self.0[at + BIRTHDAY + 1], self.0[at + BIRTHDAY]),
                    bells: self.hidden(at + WALLET).saturating_add(self.hidden(at + BANK)),
                    played: u32::from_le_bytes(self.0[at + PLAYED..at + PLAYED + 4].try_into().unwrap()),
                })
            })
            .collect()
    }

    /// the numbers of the villagers who live there
    pub fn villagers(&self) -> Vec<u16> {
        const FIRST: usize = 0x292D0;
        const EACH: usize = 0x2518;
        (0..10).map(|n| &self.0[FIRST + EACH * n..]).map(|one| u16::from_le_bytes([one[0], one[1]])).filter(|&id| id != 0xFFFF).collect()
    }

    /// another look for the resident in that place
    pub fn dress(&mut self, index: usize, looks: Looks, woman: bool, clothes: Clothes) -> Result<(), String> {
        if index >= RESIDENTS || looks.iter().zip(KINDS).any(|(&look, kinds)| look >= kinds) {
            return Err("aparência fora do que o jogo tem".into());
        }
        let at = FIRST + EACH * index;
        // one starter for another only: nothing got in the title is lost, nothing's had for free
        let worn = self.clothes(at);
        if (0..3).any(|n| clothes[n] != worn[n] && (worn[n] == OWN || clothes[n] as usize >= STARTERS[n].len())) {
            return Err("só uma roupa inicial pode ser trocada por outra".into());
        }
        for n in 0..3 {
            if clothes[n] != worn[n] {
                self.0[at + WORN[n]..][..2].copy_from_slice(&STARTERS[n][clothes[n] as usize].to_le_bytes());
            }
        }
        self.0[at + LOOKS..at + LOOKS + 5].copy_from_slice(&looks);
        // everywhere at once, or what's theirs would be somebody else's
        let who: [u8; WHO_SIZE] = self.0[at + WHO..at + WHO + WHO_SIZE].try_into().unwrap();
        if (who[WHO_WOMAN] == 1) != woman {
            for place in (0..=SIZE - WHO_SIZE).step_by(2) {
                if self.0[place..place + WHO_SIZE] == who {
                    self.0[place + WHO_WOMAN] = woman as u8;
                }
            }
        }
        seal(&mut self.0);
        Ok(())
    }

    fn number(&self, at: usize) -> Option<u32> {
        read_number(self.0[at..at + 8].try_into().unwrap())
    }

    /// nothing if one of its numbers isn't as it should be
    pub fn bag(&self, index: usize) -> Option<Bag> {
        let at = FIRST + EACH * index;
        let word = |at: usize| u32::from_le_bytes(self.0[at..at + 4].try_into().unwrap());
        Some(Bag {
            slots: std::array::from_fn(|n| word(at + POCKETS + n * 4)),
            belt: std::array::from_fn(|n| word(at + BELT as usize + n * 4)),
            hand: word(at + HAND as usize),
            held: std::array::from_fn(|n| self.0[at + HELD + n] != 0),
            wallet: self.number(at + WALLET)?,
            bank: self.number(at + BANK)?,
        })
    }

    /// other things in the pockets, other bells
    pub fn pack(&mut self, index: usize, bag: &Bag) -> Result<(), String> {
        let now = (index < RESIDENTS).then(|| self.bag(index)).flatten().ok_or("os Bells deste save não conferem")?;
        if bag.wallet > WALLET_MOST || bag.bank > BANK_MOST || (0..SLOTS).any(|n| now.held[n] && bag.slots[n] != now.slots[n]) {
            return Err("bolsa fora do que o jogo aceita".into());
        }
        // only tools for tools
        let ours = |item: u32| item == EMPTY || belongs(item);
        if bag.belt.iter().chain([&bag.hand]).zip(now.belt.iter().chain([&now.hand])).any(|(&to, &from)| to != from && !(ours(to) && ours(from))) {
            return Err("bolsa fora do que o jogo aceita".into());
        }
        let at = FIRST + EACH * index;
        self.0[at + HAND as usize..][..4].copy_from_slice(&bag.hand.to_le_bytes());
        for (n, item) in bag.belt.iter().enumerate() {
            self.0[at + BELT as usize + n * 4..][..4].copy_from_slice(&item.to_le_bytes());
        }
        for (n, item) in bag.slots.iter().enumerate() {
            self.0[at + POCKETS + n * 4..][..4].copy_from_slice(&item.to_le_bytes());
        }
        for (place, before, value) in [(at + WALLET, now.wallet, bag.wallet), (at + BANK, now.bank, bag.bank)] {
            if before != value {
                let mixed = write_number(value, self.0[place..place + 8].try_into().unwrap());
                self.0[place..place + 8].copy_from_slice(&mixed);
            }
        }
        seal(&mut self.0);
        Ok(())
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_is_crc32c() {
        assert_eq!(sum(b"123456789"), 0xE306_9283);
    }

    #[test]
    fn only_the_bag_and_its_sums_change() {
        let Ok(path) = std::env::var("SAVE") else { return };
        let was = std::fs::read(path).unwrap();
        let mut save = Save::read(was.clone()).unwrap();
        let own = save.bag(0).unwrap();
        println!("{own:x?}");
        let mut other = own.clone();
        (other.slots[15], other.wallet, other.bank) = (0x9_2094, 99_999, 123_456_789);
        save.pack(0, &other).unwrap();
        assert_eq!(Save::read(save.bytes().to_vec()).unwrap().bag(0), Some(other.clone()));
        let at = FIRST + PART + 4;
        let places = [at..at + 4, FIRST + POCKETS + 60..FIRST + POCKETS + 64, FIRST + WALLET..FIRST + WALLET + 8, FIRST + BANK..FIRST + BANK + 8];
        assert!((0..SIZE).filter(|&i| save.bytes()[i] != was[i]).all(|i| places.iter().any(|place| place.contains(&i))));
        other.belt[3] = 0x2500;
        assert!(save.pack(0, &other).is_err());
        (other.belt[3], other.belt[0], other.hand) = (0x334D, 0x3365, 0x3358);
        assert!(save.pack(0, &other).is_err());
        other.hand = if own.hand == EMPTY { 0x3357 } else { EMPTY };
        save.pack(0, &other).unwrap();
        assert_eq!(Save::read(save.bytes().to_vec()).unwrap().bag(0), Some(other.clone()));
        other.wallet += 1;
        assert!(save.pack(0, &other).is_err());
        save.pack(0, &own).unwrap();
        assert_eq!(save.bytes(), was);
        // what the title keeps hold of isn't changed
        save.0[FIRST + HELD + 3] = 4;
        let mut held = save.bag(0).unwrap();
        assert!(held.held[3]);
        held.slots[3] = 0x2001;
        assert!(save.pack(0, &held).is_err());
    }

    #[test]
    fn only_the_looks_and_their_sum_change() {
        let Ok(path) = std::env::var("SAVE") else { return };
        let was = std::fs::read(path).unwrap();
        let mut save = Save::read(was.clone()).unwrap();
        let who = save.residents();
        println!("{who:?}");
        assert_eq!(who.len(), 1);
        assert_eq!(save.villagers(), [0xE5, 0xDA, 0xD7, 0x143, 0x67]);
        assert!(save.dress(0, [34, 0, 0, 0, 0], false, who[0].clothes).is_err());
        assert_eq!(save.bytes(), was);
        save.dress(0, [20, 14, 3, 4, 9], false, who[0].clothes).unwrap();
        let changed: Vec<usize> = (0..SIZE).filter(|&i| save.bytes()[i] != was[i]).collect();
        assert!(changed.iter().all(|&i| (0xA0..0xA9).contains(&i)), "{changed:x?}");
        let mut again = Save::read(save.bytes().to_vec()).unwrap();
        assert_eq!(again.residents()[0].looks, [20, 14, 3, 4, 9]);
        again.dress(0, who[0].looks, false, who[0].clothes).unwrap();
        assert_eq!(again.bytes(), was);
        // a woman, in each place that says who it is, and nothing but the sums besides
        again.dress(0, who[0].looks, true, who[0].clothes).unwrap();
        if let Ok(out) = std::env::var("EDITED") {
            std::fs::write(out, again.bytes()).unwrap();
        }
        assert!(Save::read(again.bytes().to_vec()).unwrap().residents()[0].woman);
        let summed: Vec<usize> = sums().map(|(at, _)| at).collect();
        let changed: Vec<usize> = (0..SIZE).filter(|&i| again.bytes()[i] != was[i] && !summed.iter().any(|at| (*at..at + 4).contains(&i))).collect();
        println!("sexo em {changed:x?}");
        assert_eq!(changed.len(), 12);
        again.dress(0, who[0].looks, false, who[0].clothes).unwrap();
        assert_eq!(again.bytes(), was);
        // other clothes: their numbers and the sum, back again to the very save
        assert_eq!(who[0].clothes, [12, 0, 0]);
        assert!(again.dress(0, who[0].looks, false, [48, 0, 0]).is_err() && again.dress(0, who[0].looks, false, [OWN, 0, 0]).is_err());
        again.dress(0, who[0].looks, false, [1, 2, 3]).unwrap();
        let changed: Vec<usize> = (0..SIZE).filter(|&i| again.bytes()[i] != was[i]).collect();
        assert!(changed.iter().all(|i| (0xA0..0xA4).contains(i) || [0xB2, 0xB3, 0xBE, 0xBF, 0xC2, 0xC3].contains(i)), "{changed:x?}");
        if let Ok(out) = std::env::var("DRESSED") {
            std::fs::write(out, again.bytes()).unwrap();
        }
        again.dress(0, who[0].looks, false, who[0].clothes).unwrap();
        assert_eq!(again.bytes(), was);
        // what's been got in the title stays
        again.0[0xB2] = 1;
        assert_eq!(again.clothes(FIRST), [OWN, 0, 0]);
        assert!(again.dress(0, who[0].looks, false, [1, 0, 0]).is_err() && again.dress(0, who[0].looks, false, [OWN, 1, 0]).is_ok());
        let mut broken = was.clone();
        broken[0x5000] ^= 1;
        assert!(Save::read(broken).is_err() && Save::read(vec![0; 9]).is_err());
    }
}
