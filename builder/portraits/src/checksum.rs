//! the sums a save is checked by, as the launcher has them in src/save.rs
const RESIDENTS: usize = 4;
const FIRST: usize = 0xA0;
const EACH: usize = 0xA480;
const PART: usize = 0x6B84;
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
