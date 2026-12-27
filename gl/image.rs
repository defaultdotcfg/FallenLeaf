//! a ROM file read a piece at a time: what's asked for first at once, the rest in the background

use std::cell::UnsafeCell;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::FsError;

const PIECE: usize = 1 << 20;

/// run by the thread that reads ahead b4 anything else, to move it to a core of its own
pub static READER_STARTS: OnceLock<fn()> = OnceLock::new();

/// how many wait for a piece of any file, the threads reading ahead leave the card to them
static WAITING: AtomicUsize = AtomicUsize::new(0);

/// keeps the threads reading ahead from starting: the Switch's card has whoever opens a file or lists a folder wait
/// for as long as another thread keeps reading
pub static HOLD: AtomicBool = AtomicBool::new(false);

/// the pieces of a file to read b4 the others, by its name: what's asked for first, in that order
pub static FIRST: OnceLock<fn(&str) -> Vec<usize>> = OnceLock::new();

/// how often the title went to its files and for how many us, then the same for the pieces it had to wait for
pub static SPENT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// what the title does w/ its files, the threads reading ahead leave the card to it while one of these lives: opening
/// a small file of its own took 7 s next to them on the Switch
pub struct Quiet(std::time::Instant);

impl Quiet {
    pub fn now() -> Quiet {
        WAITING.fetch_add(1, Ordering::AcqRel);
        Quiet(std::time::Instant::now())
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        WAITING.fetch_sub(1, Ordering::AcqRel);
        spent(0, self.0);
    }
}

fn spent(what: usize, since: std::time::Instant) {
    SPENT[what].fetch_add(1, Ordering::Relaxed);
    SPENT[what + 1].fetch_add(since.elapsed().as_micros() as u64, Ordering::Relaxed);
}

static READERS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());
static STOP: AtomicBool = AtomicBool::new(false);

/// nothing is read ahead any more, waits for what's under way: the program is ending
pub fn finish() {
    STOP.store(true, Ordering::Release);
    let readers = std::mem::take(&mut *READERS.lock().unwrap_or_else(|held| held.into_inner()));
    readers.into_iter().for_each(|reader| drop(reader.join()));
}

pub struct RomImage {
    path: PathBuf,
    /// a piece's bytes are written once, w/ the file held, b4 the piece is marked and never after
    map: UnsafeCell<Vec<u8>>,
    len: usize,
    held: Vec<AtomicBool>,
    file: Mutex<std::fs::File>,
}

// SAFETY: see map, bytes are only given out once their piece is marked
unsafe impl Sync for RomImage {}
unsafe impl Send for RomImage {}

impl std::fmt::Debug for RomImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RomImage").field("path", &self.path).field("len", &self.len).finish()
    }
}

impl RomImage {
    pub fn open(path: impl AsRef<Path>) -> Result<RomImage, FsError> {
        let path = path.as_ref().to_path_buf();
        let file = std::fs::File::open(&path)?;
        let len = file.metadata()?.len() as usize;
        let held = (0..len.div_ceil(PIECE)).map(|_| AtomicBool::new(false)).collect();
        let image = RomImage { path, map: UnsafeCell::new(vec![0; len]), len, held, file: Mutex::new(file) };
        // the headers, and what a CIA keeps at its end
        image.need(0, PIECE)?;
        image.need(len.saturating_sub(PIECE), PIECE)?;
        Ok(image)
    }

    /// reads what isn't yet, front to back, on a thread of its own
    pub fn read_ahead(image: &Arc<RomImage>) {
        let image = image.clone();
        let made = std::thread::Builder::new().name("rom".into()).stack_size(256 << 10).spawn(move || {
            if let Some(starts) = READER_STARTS.get() {
                starts();
            }
            let name = image.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let count = image.held.len();
            let first = FIRST.get().map(|first| first(&name)).unwrap_or_default();
            for piece in first.into_iter().filter(|&piece| piece < count).chain(0..count) {
                if image.held[piece].load(Ordering::Acquire) {
                    continue;
                }
                // the program closed the title
                if Arc::strong_count(&image) == 1 || STOP.load(Ordering::Acquire) {
                    return;
                }
                // a lock goes to whoever asks first when it's let go, which would be this thread again each time
                while !STOP.load(Ordering::Acquire) && (HOLD.load(Ordering::Acquire) || WAITING.load(Ordering::Acquire) > 0) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                // (whoever needs it reports it)
                if image.piece(piece).is_err() {
                    return;
                }
                // whoever wants the card for something else gets it now
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        match made {
            Ok(thread) => READERS.lock().unwrap_or_else(|held| held.into_inner()).push(thread),
            Err(error) => log::warn!("no thread to read ahead, {error}"),
        }
    }

    fn piece(&self, piece: usize) -> Result<(), FsError> {
        if self.held[piece].load(Ordering::Acquire) {
            return Ok(());
        }
        let mut file = self.file.lock().unwrap_or_else(|held| held.into_inner());
        if self.held[piece].load(Ordering::Acquire) {
            return Ok(());
        }
        let start = piece * PIECE;
        let length = PIECE.min(self.len - start);
        // SAFETY: inside the map, and nobody was given these bytes as the piece isn't marked
        let out = unsafe { std::slice::from_raw_parts_mut((*self.map.get()).as_mut_ptr().add(start), length) };
        #[cfg(test)]
        std::thread::sleep(std::time::Duration::from_millis(tests::SLOW.load(Ordering::Relaxed)));
        file.seek(SeekFrom::Start(start as u64))?;
        file.read_exact(out)?;
        self.held[piece].store(true, Ordering::Release);
        Ok(())
    }

    /// makes sure a range is there, what lies past the end is left out
    pub fn need(&self, start: usize, length: usize) -> Result<(), FsError> {
        let end = start.saturating_add(length).min(self.len);
        if start < end {
            for piece in start / PIECE..=(end - 1) / PIECE {
                if !self.held[piece].load(Ordering::Acquire) {
                    WAITING.fetch_add(1, Ordering::AcqRel);
                    let since = std::time::Instant::now();
                    let read = self.piece(piece);
                    spent(2, since);
                    WAITING.fetch_sub(1, Ordering::AcqRel);
                    read?;
                }
            }
        }
        Ok(())
    }

    /// a range of the file, none when it isn't all inside or can't be read
    pub fn part(&self, start: usize, length: usize) -> Option<&[u8]> {
        let end = start.checked_add(length)?;
        if end > self.len {
            return None;
        }
        if let Err(error) = self.need(start, length) {
            log::error!("{} can't be read, {error}", self.path.display());
            return None;
        }
        self.held().get(start..end)
    }

    /// the whole file as far as it is read, zeros elsewhere: only for who made sure of what they look at
    pub fn held(&self) -> &[u8] {
        // SAFETY: the length never changes
        unsafe { std::slice::from_raw_parts((*self.map.get()).as_ptr(), self.len) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// the whole file, read to the end first
    pub fn data(&self) -> &[u8] {
        if let Err(error) = self.need(0, self.len) {
            log::error!("{} can't be read, {error}", self.path.display());
        }
        self.held()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// how long a piece takes at least, in ms
    pub static SLOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// who asks for a piece gets it next, not once the thread reading ahead is thru the file
    #[test]
    fn reading_ahead_gives_way() {
        let path = std::env::temp_dir().join(format!("zakuro-way-{}", std::process::id()));
        std::fs::write(&path, vec![7u8; 100 * PIECE]).unwrap();
        SLOW.store(10, Ordering::Relaxed);
        let image = Arc::new(RomImage::open(&path).unwrap());
        RomImage::read_ahead(&image);
        std::thread::sleep(std::time::Duration::from_millis(30));
        let start = std::time::Instant::now();
        for piece in [60, 70, 80, 90] {
            assert_eq!(image.part(piece * PIECE, 1).unwrap(), &[7]);
        }
        let took = start.elapsed();
        SLOW.store(0, Ordering::Relaxed);
        std::fs::remove_file(path).unwrap();
        println!("four pieces in {took:?}");
        assert!(took.as_millis() < 200, "{took:?}");
    }

    /// the pieces named first come first, and none while the title is at its files
    #[test]
    fn reading_ahead_starts_w_the_named_and_stops_for_the_title() {
        let path = std::env::temp_dir().join(format!("zakuro-first-{}", std::process::id()));
        std::fs::write(&path, vec![7u8; 60 * PIECE]).unwrap();
        let _ = FIRST.set(|name| if name.starts_with("zakuro-first") { vec![40, 20, 999, 30] } else { Vec::new() });
        SLOW.store(5, Ordering::Relaxed);
        let image = Arc::new(RomImage::open(&path).unwrap());
        let held = || image.held.iter().enumerate().filter(|(_, held)| held.load(Ordering::Acquire)).map(|(i, _)| i).collect::<Vec<_>>();
        RomImage::read_ahead(&image);
        while held().len() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!([0, 20, 30, 40, 59].iter().all(|piece| held().contains(piece)), "{:?}", held());
        let quiet = Quiet::now();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let then = held().len();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(held().len(), then);
        drop(quiet);
        while held().len() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        SLOW.store(0, Ordering::Relaxed);
        assert!(SPENT[0].load(Ordering::Relaxed) == 1 && SPENT[1].load(Ordering::Relaxed) >= 130_000);
        std::fs::remove_file(path).unwrap();
    }

    /// any part reads as the file has it, whatever was read b4 and w/ the rest coming in meanwhile
    #[test]
    fn parts_are_the_files_own_bytes() {
        let bytes: Vec<u8> = (0..5 * PIECE + 777).map(|i| (i * 31 + i / 251) as u8).collect();
        let path = std::env::temp_dir().join(format!("zakuro-image-{}", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        for ahead in [false, true] {
            let image = Arc::new(RomImage::open(&path).unwrap());
            if ahead {
                RomImage::read_ahead(&image);
            }
            for (start, length) in [(2 * PIECE - 5, 10), (3 * PIECE + 9, PIECE), (0, 1), (5 * PIECE, 777), (4 * PIECE, 0)] {
                assert_eq!(image.part(start, length).unwrap(), &bytes[start..start + length]);
            }
            assert!(image.part(5 * PIECE, 778).is_none());
            assert!(image.data() == &bytes[..]);
        }
        std::fs::remove_file(path).unwrap();
    }
}
