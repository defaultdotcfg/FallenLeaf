//! lets things that aren't fruit lie in the pockets many to a place. The title already counts what's in a basket in the upper
//! half of an item: a few of its functions are changed in memory so that a shell or a fish w/ a count there is a basket of
//! its own kind to it, w/ its own name, picture and price. The changed functions run in the interpreter
use zakuro_core::memory::{MemoryRegion, MemoryState, Permission};
use zakuro_core::System;

/// where our code and our copy of the title's table of items go, near enough to its code for a branch
const CODE: u32 = 0x0200_0000;
const TABLE: u32 = CODE + 0x1000;
const ITEMS: usize = 0x172B;
const RECORD: usize = 30;
const SIZE: u32 = 0x1000 + ((ITEMS * RECORD) as u32).next_multiple_of(0x1000);
/// the title keeps the table's address here once it's loaded
const PLACE: u32 = 0xA1_9390;
/// the kind in each record, and a basket's
const KIND: usize = 10;
const BASKET: u8 = 0x75;

/// scripts/stacks.s
const OURS: [u32; 118] = [
    0xE1D010B0, 0xE3C11902, 0xE2411A02, 0xE59F21AC, 0xE1510002, 0x2A00000B, 0xE1D020B2, 0xE59F01A0,
    0xE5900004, 0xE3500000, 0x012FFF1E, 0xE3C22903, 0xE2422001, 0xE3520013, 0x359F0188, 0xE0611201,
    0xE0800081, 0xE12FFF1E, 0xE3A00000, 0xE12FFF1E, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0xE1D010B2, 0xE3C11903, 0xE2411001, 0xE3510013, 0x2A000012, 0xE52D3004, 0xE1D010B0, 0xE3C11902,
    0xE2412A02, 0xE59F3114, 0xE1520003, 0x2A00000A, 0xE2423018, 0xE3530012, 0x3A000007, 0xE59F3108,
    0xE0622202, 0xE7D33082, 0xE3530075, 0x1A000002, 0xE49D3004, 0xE1A00001, 0xE12FFF1E, 0xE49D3004,
    0xE92D41F0, 0xE59FF0E4, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0xE1D010B2, 0xE3C11903, 0xE2411001, 0xE3510013, 0x2A000015, 0xE52D3004, 0xE1D010B0, 0xE3C11902,
    0xE2412A02, 0xE59F3094, 0xE1520003, 0x2A00000D, 0xE2423018, 0xE3530012, 0x3A00000A, 0xE59F3088,
    0xE0622202, 0xE7D33082, 0xE3530075, 0x1A000005, 0xE1D010B2, 0xE2011903, 0xE1C010B2, 0xE49D3004,
    0xE3A00000, 0xE12FFF1E, 0xE49D3004, 0xE92D41F0, 0xE59FF05C, 0x00000000, 0x00000000, 0x00000000,
    0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0xE1D020B2, 0xE3C11903, 0xE3510014, 0x33A01014, 0xE2022903, 0xE1811002, 0xE1C010B2, 0xE12FFF1E,
    0x0000172B, 0x00A1938C, 0x02001000, 0x0200100A, 0x0076A3F0, 0x006BC004,
];
/// a function of the title's, how it begins, and where ours is
/// The title keeps how long a fish or an insect is where a basket has its count: 20 and more is that, and it's never less
const CHANGED: [(u32, u32, u32); 4] = [(0x53_6854, 0xE92D_4010, 0), (0x76_A3EC, 0xE92D_41F0, 0x80), (0x6B_C000, 0xE92D_41F0, 0x100), (0x6B_A89C, 0xE1D0_20B2, 0x1A0)];

/// how many go in a basket, the title's own say nine
pub use super::pockets::MOST;
/// where the title says so: what it compares w/ or gives, and how far that is from the most there can be
const LIMITS: [(u32, i32); 19] = [
    (0x30_56FC, -2), (0x6B_BFBC, -2), (0x6B_C398, -2), (0x6B_C3A4, -2), (0x6B_C3DC, -2), (0x76_A0C0, -2), (0x76_CA08, -2),
    (0x19_995C, 0), (0x19_9964, 0), (0x19_9970, 1), (0x19_99B0, 0), (0x19_9D70, 0), (0x19_9DAC, 0),
    (0x4D_E610, 0), (0x4D_E618, 0), (0x4D_E624, 1), (0x4D_E780, 0), (0x4D_E9A8, 0), (0x4D_E9E0, 0),
];

/// the kinds that go together: insects, fish, what divers bring up, fossils once they're known, shells, mushrooms, ores and gems
pub fn stacks(kind: u8) -> bool {
    matches!(kind, 0x24 | 0x27 | 0x28 | 0x2C | 0x3C | 0x3E | 0x42 | 0x43)
}

fn word(system: &mut System, at: u32) -> u32 {
    let mut bytes = [0u8; 4];
    system.memory.read_bytes(at, &mut bytes);
    u32::from_le_bytes(bytes)
}

fn jump(from: u32, to: u32) -> u32 {
    0xEA00_0000 | (to.wrapping_sub(from + 8) >> 2 & 0xFF_FFFF)
}

/// the title's table of items, once it's there
fn table(system: &mut System) -> Option<Vec<u8>> {
    let from = word(system, PLACE);
    if from == 0 {
        return None;
    }
    let mut table = vec![0u8; ITEMS * RECORD];
    system.memory.read_bytes(from, &mut table);
    // its place may be known a moment b4 what's in it: oranges are a basket
    (table[0x19 * RECORD + KIND] == BASKET).then_some(table)
}

/// functions that aren't as they were recompiled go to the interpreter
fn recheck(system: &mut System) -> usize {
    let Some(mut library) = system.recompiled.take() else { return 0 };
    let count = library.check(&mut system.memory);
    system.recompiled = Some(library);
    count as usize
}

/// changes the title, once its table's there. Whether it's changed now, and what the log should say
pub fn change(system: &mut System) -> (bool, Option<String>) {
    if word(system, CHANGED[0].0) == jump(CHANGED[0].0, CODE) {
        // a state kept w/ it changed, maybe by a version b4 this one. This run's own code for them may still be on
        system.memory.write_bytes(CODE, &OURS.iter().flat_map(|word: &u32| word.to_le_bytes()).collect::<Vec<_>>());
        for (at, begins, ours) in CHANGED {
            if word(system, at) == begins {
                system.memory.write32_privileged(at, jump(at, CODE + ours));
            }
        }
        recheck(system);
        return (true, None);
    }
    let Some(mut table) = table(system) else { return (false, None) };
    if CHANGED.iter().any(|&(at, begins, _)| word(system, at) != begins) || LIMITS.iter().any(|&(at, more)| word(system, at) & 0xFFF != (9 + more) as u32) {
        return (false, Some("bolsos: outra versao do jogo, sem pilhas".into()));
    }
    if system.memory.mapping_at(CODE).is_none() {
        let Some(block) = [MemoryRegion::System, MemoryRegion::Base, MemoryRegion::Application].into_iter().find_map(|region| system.memory.phys.allocate(region, SIZE)) else {
            return (false, Some("bolsos: sem memoria para as pilhas".into()));
        };
        system.memory.map(CODE, block.addr, block.size, Permission::READ | Permission::WRITE, MemoryState::Private);
    }
    for record in table.chunks_mut(RECORD) {
        if stacks(record[KIND]) {
            record[KIND] = BASKET;
        }
    }
    system.memory.write_bytes(TABLE, &table);
    system.memory.write_bytes(CODE, &OURS.iter().flat_map(|word: &u32| word.to_le_bytes()).collect::<Vec<_>>());
    // the title can't write its own code, so not as it would
    let written = CHANGED.iter().all(|&(at, _, ours)| system.memory.write32_privileged(at, jump(at, CODE + ours)))
        && LIMITS.iter().all(|&(at, more)| {
            let word = word(system, at) & !0xFFF | (MOST as i32 + more) as u32;
            system.memory.write32_privileged(at, word)
        });
    let count = recheck(system);
    (written, Some(format!("bolsos: pilhas {}, {count} funcoes do jogo trocadas", if written { "ligadas" } else { "sem o codigo" })))
}
