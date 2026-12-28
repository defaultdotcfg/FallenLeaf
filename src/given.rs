//! the pictures and the new towns, which come out of the title: in here when the port is built w/ them, or from an object of
//! their own, linked in where each person's port is put together

#[cfg(not(feature = "given"))]
mod place {
    pub fn town() -> &'static [u8] { include_bytes!("town.bin") }
    pub fn looks() -> &'static [u8] { include_bytes!("looks.bin") }
    pub fn wear() -> &'static [u8] { include_bytes!("wear.bin") }
    /// put on the card by hand then, from ferramentas/mkmod.py
    pub fn mods() -> &'static [u8] { &[] }
}

#[cfg(feature = "given")]
mod place {
    extern "C" {
        static given_town: [u8; 0];
        static given_looks: [u8; 0];
        static given_wear: [u8; 0];
        static given_mods: [u8; 0];
        /// how long each is, in that order
        static given_sizes: [u64; 4];
    }
    fn piece(start: *const u8, which: usize) -> &'static [u8] {
        // SAFETY: the object holds them as its sizes say, for as long as the program runs
        unsafe { std::slice::from_raw_parts(start, given_sizes[which] as usize) }
    }
    pub fn town() -> &'static [u8] { piece(&raw const given_town as *const u8, 0) }
    pub fn looks() -> &'static [u8] { piece(&raw const given_looks as *const u8, 1) }
    pub fn wear() -> &'static [u8] { piece(&raw const given_wear as *const u8, 2) }
    pub fn mods() -> &'static [u8] { piece(&raw const given_mods as *const u8, 3) }
}

pub use place::{looks, mods, town, wear};
