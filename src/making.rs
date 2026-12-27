//! what somebody has settled on so far for a new town, step by step like the title asks
use crate::canvas::Rect;
use crate::launcher::{split, Choice, KINDS};
use crate::profiles::Profile;
use crate::save::Save;
use crate::town::{longest, stir, Kit, Map, Wishes};

pub const STEPS: [&str; 8] = ["Seu nome", "Sua cidade", "Seu aniversário", "Sua aparência", "O mapa", "Lugar da barraca", "Vizinhos", "Tudo certo?"];
pub const NAMES: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];
/// where the map is on the screen, eight pixels a cell
pub const MAP: Rect = [48, 104, 640, 512];

/// a map that was drawn, kept in case it's wanted after all
pub struct Drawn {
    pub map: Map,
    pub picture: (Vec<u8>, (i32, i32)),
    pub icons: &'static [u8],
    pub tent: (usize, usize),
}

impl Drawn {
    pub fn new(bytes: Vec<u8>, kit: &Kit) -> Result<Drawn, String> {
        let map = Map::new(bytes, kit)?;
        Ok(Drawn { picture: map.picture(kit), icons: kit.icons, tent: map.closest(40, 36), map })
    }
}

pub struct Making {
    /// the profile it's for, none for a new one
    pub into: Option<Profile>,
    pub step: usize,
    pub name: String,
    pub town: String,
    /// day and month
    pub birthday: (u8, u8),
    pub looks: Choice,
    /// the looks' row it's at
    pub row: usize,
    pub maps: Vec<Drawn>,
    pub at: usize,
    /// who was chosen, by their place in the kit
    pub friends: Vec<usize>,
    /// those of them that were drawn, the next draw puts others there
    pub drawn: Vec<usize>,
    pub species: usize,
}

impl Making {
    pub fn new(into: Option<Profile>, luck: &mut u64) -> Making {
        let looks = std::array::from_fn(|n| (stir(luck) % KINDS[n] as u32) as u8);
        Making { into, step: 0, name: String::new(), town: String::new(), birthday: (1, 1), looks, row: 0, maps: Vec::new(), at: 0, friends: Vec::new(), drawn: Vec::new(), species: 0 }
    }

    pub fn turn(&mut self, month: bool, up: bool) {
        let (day, now) = &mut self.birthday;
        let round = |value: u8, most: u8| if up { value % most + 1 } else { (value + most - 2) % most + 1 };
        if month {
            *now = round(*now, 12);
            // (the 29th of February is a birthday like any other)
            *day = (*day).min(longest(*now, true));
        } else {
            *day = round(*day, longest(*now, true));
        }
    }

    /// the tent to the place closest to where a finger was
    pub fn put(&mut self, (x, y): (i32, i32)) {
        if let Some(drawn) = self.maps.get_mut(self.at) {
            drawn.tent = drawn.map.closest((x - MAP[0]) / 8, (y - MAP[1]) / 8);
        }
    }

    /// the free places filled, and those a draw had filled again, w/ others. The ones chosen stay; whether there was a place
    pub fn draw(&mut self, kit: &Kit, luck: &mut u64) -> bool {
        let (was, drawn) = (self.friends.clone(), std::mem::take(&mut self.drawn));
        self.friends.retain(|who| !drawn.contains(who));
        let chosen = self.friends.len();
        for _ in 0..20 {
            self.friends = kit.company(&self.friends[..chosen], luck).to_vec();
            if self.friends[chosen..].iter().all(|who| !was.contains(who)) {
                break;
            }
        }
        self.drawn = self.friends[chosen..].to_vec();
        !self.drawn.is_empty()
    }

    /// one out again, by its place
    pub fn part(&mut self, at: usize) {
        let who = self.friends.remove(at);
        self.drawn.retain(|&one| one != who);
    }

    pub fn species(kit: &Kit) -> Vec<&'static str> {
        let mut all: Vec<&str> = kit.villagers.iter().map(|one| one.species).collect();
        // é by its e
        all.sort_by_key(|name| crate::words::t(name).replace(['á', 'ã'], "a"));
        all.dedup();
        all
    }

    /// those of the species that's shown, by name
    pub fn listed(&self, kit: &Kit) -> Vec<usize> {
        let shown = Self::species(kit)[self.species];
        let mut all: Vec<usize> = (0..kit.villagers.len()).filter(|&n| kit.villagers[n].species == shown).collect();
        all.sort_by_key(|&n| kit.villagers[n].name);
        all
    }

    /// `stamp` as in 2026-12-27_12-05-33
    pub fn save(&self, kit: &Kit, stamp: &str, luck: &mut u64) -> Result<Vec<u8>, String> {
        let drawn = self.maps.get(self.at).ok_or("falta o mapa")?;
        let numbers: Vec<u32> = stamp.split(['-', '_']).map_while(|part| part.parse().ok()).collect();
        let [year, month, day, hour, minute, second] = numbers[..] else { return Err("o relógio do console não respondeu".into()) };
        if !(2012..=2050).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err("acerte a data do console antes".into());
        }
        let mut number = || (1 + stir(luck) % 0xFFFE) as u16;
        let numbers = (number(), number());
        let wishes = Wishes {
            name: self.name.clone(),
            town: self.town.clone(),
            birthday: self.birthday,
            tent: drawn.tent,
            villagers: kit.company(&self.friends, luck),
            day: (year as u16, month as u8, day as u8),
            clock: hour * 3600 + minute * 60 + second,
            fruit: (stir(luck) % 5) as u8,
            numbers,
        };
        let mut save = Save::read(kit.save(&drawn.map, &wishes, Some(luck))?)?;
        let (looks, woman, clothes) = split(self.looks);
        save.dress(0, looks, woman, clothes)?;
        Ok(save.bytes().to_vec())
    }
}
