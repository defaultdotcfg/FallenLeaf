//! what the title hears: a headset's mic in the console's jack (or a USB one), made as loud as a voice should be
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use zakuro_core::microphone::Microphone;

/// samples a second, as the console gives them
pub const RATE: f64 = 48000.0;
/// how much waits b4 the title hears any, about 60 ms, and how much is too far behind
const START: usize = 2880;
const MOST: usize = 14400;
/// how loud a voice should come out at its loudest. The title takes a tenth to all of the scale; a hundredth it doesn't hear,
/// four times too much it doesn't understand
const LOUD: f32 = 0.4;
/// under this it's the room, nobody's talking
const QUIET: f32 = 0.012;
const MOST_GAIN: f32 = 12.0;

/// what was heard and the title hasn't got yet
pub struct Ear {
    heard: VecDeque<f32>,
    /// how far the title is between two samples
    fraction: f64,
    dry: bool,
    /// how loud the voice has been
    voice: f32,
    /// the loudest since it was last told, for the log
    peak: f32,
}

impl Default for Ear {
    fn default() -> Ear {
        Ear { heard: VecDeque::new(), fraction: 0.0, dry: true, voice: 0.05, peak: 0.0 }
    }
}

impl Ear {
    /// left and right pairs as they come. A headset has one mic, it may only be on one side
    pub fn hear(&mut self, pairs: &[[i16; 2]]) {
        let side = |i: usize| pairs.iter().map(|pair| f32::from(pair[i]).abs()).fold(0.0, f32::max) / 32768.0;
        let sides = [side(0), side(1)];
        let peak = sides[0].max(sides[1]);
        let both = sides[0].min(sides[1]) > peak * 0.3;
        self.peak = self.peak.max(peak);
        if peak > self.voice {
            self.voice = peak;
        } else if peak > QUIET {
            // half as loud after some three seconds of talking softer
            self.voice += (peak - self.voice) * 0.005 * pairs.len() as f32 / 1024.0;
        }
        let gain = (LOUD / self.voice).min(MOST_GAIN);
        self.heard.extend(pairs.iter().map(|pair| {
            let pair = pair.map(|v| f32::from(v) / 32768.0);
            (if both { (pair[0] + pair[1]) / 2.0 } else { pair[(sides[1] > sides[0]) as usize] }) * gain
        }));
        if self.heard.len() > MOST {
            let excess = self.heard.len() - START;
            self.heard.drain(..excess);
        }
    }

    /// that many at the title's rate, each the mean of what it stands for; silence when there's none
    pub fn give(&mut self, rate: f64, out: &mut [f32]) {
        let step = RATE / rate.max(1.0);
        for out in out {
            if self.dry && self.heard.len() >= START {
                self.dry = false;
            }
            let end = self.fraction + step;
            let count = end as usize;
            if self.dry || self.heard.len() < count.max(1) {
                (self.dry, *out) = (true, 0.0);
                continue;
            }
            *out = if count == 0 { self.heard[0] } else { self.heard.drain(..count).sum::<f32>() / count as f32 };
            self.fraction = end - count as f64;
        }
    }

    /// the loudest since the last time, and how much louder it's made
    pub fn told(&mut self) -> (f32, f32) {
        (std::mem::take(&mut self.peak), (LOUD / self.voice).min(MOST_GAIN))
    }
}

/// the title's end of it
pub struct Listener(pub Arc<Mutex<Ear>>);

impl Microphone for Listener {
    fn sampling(&mut self, on: bool) {
        if on {
            if let Ok(mut ear) = self.0.lock() {
                ear.heard.clear();
                ear.dry = true;
            }
        }
    }

    fn read(&mut self, rate: f64, out: &mut [f32]) {
        match self.0.lock() {
            Ok(mut ear) => ear.give(rate, out),
            Err(_) => out.fill(0.0),
        }
    }
}

#[cfg(target_os = "horizon")]
pub use console::Mic;

#[cfg(target_os = "horizon")]
mod console {
    use super::{Arc, Ear, Listener, Mutex};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    extern "C" {
        /// 0 once it's open, else the console's own number for why it isn't
        fn nx_mic_open(name: *mut u8, room: u32) -> u32;
        /// waits for the next ones, none after a while w/o any
        fn nx_mic_hear(pairs: *mut i16) -> u32;
        fn nx_mic_close();
    }

    const BLOCK: usize = 1024;

    /// keeps the headset's mic open while the game runs
    pub struct Mic {
        ear: Arc<Mutex<Ear>>,
        stop: Arc<AtomicBool>,
        /// 0 not open yet, 1 open, else why not
        state: Arc<AtomicU32>,
        name: Arc<Mutex<String>>,
        said: u32,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Mic {
        pub fn open() -> Option<Mic> {
            let (ear, stop, state, name) = (Arc::new(Mutex::new(Ear::default())), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)), Arc::new(Mutex::new(String::new())));
            let (to, until, told, called) = (ear.clone(), stop.clone(), state.clone(), name.clone());
            let thread = std::thread::Builder::new().name("mic".into()).stack_size(64 << 10).spawn(move || {
                let mut pairs = [[0i16; 2]; BLOCK];
                while !until.load(Ordering::Relaxed) {
                    let mut text = [0u8; 256];
                    // SAFETY: as many bytes as told, closed below b4 it's opened again
                    let failed = unsafe { nx_mic_open(text.as_mut_ptr(), text.len() as u32) };
                    if let Ok(mut called) = called.lock() {
                        *called = String::from_utf8_lossy(text.split(|&b| b == 0).next().unwrap_or(&[])).into_owned();
                    }
                    told.store(if failed == 0 { 1 } else { failed }, Ordering::Release);
                    let mut nothing = 0;
                    while failed == 0 && nothing < 25 && !until.load(Ordering::Relaxed) {
                        // SAFETY: room for BLOCK pairs
                        let count = unsafe { nx_mic_hear(pairs.as_mut_ptr().cast()) } as usize;
                        nothing = if count == 0 { nothing + 1 } else { 0 };
                        if let Ok(mut ear) = to.lock() {
                            ear.hear(&pairs[..count.min(BLOCK)]);
                        }
                    }
                    if failed == 0 {
                        // SAFETY: opened above
                        unsafe { nx_mic_close() }
                    }
                    // a headset may be plugged in later
                    for _ in 0..50 {
                        if until.load(Ordering::Relaxed) { break }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            }).ok()?;
            Some(Mic { ear, stop, state, name, said: 0, thread: Some(thread) })
        }

        pub fn listener(&self) -> Listener {
            Listener(self.ear.clone())
        }

        /// for the log: whether it opened, once each time that changes, and how loud it was
        pub fn told(&mut self) -> Option<String> {
            let state = self.state.load(Ordering::Acquire);
            if state != self.said {
                self.said = state;
                let name = self.name.lock().map(|name| name.clone()).unwrap_or_default();
                return Some(if state == 1 { format!("microfone aberto: {name}") } else { format!("microfone nao abriu: 0x{state:x}, aparelhos: {name}") });
            }
            let (peak, gain) = self.ear.lock().ok()?.told();
            (state == 1 && peak > 0.002).then(|| format!("microfone: pico {:.1}%, ganho {gain:.1}", peak * 100.0))
        }
    }

    impl Drop for Mic {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(loud: f32, count: usize) -> Vec<[i16; 2]> {
        (0..count).map(|i| [((std::f32::consts::TAU * 440.0 * i as f32 / 48000.0).sin() * loud * 32767.0) as i16, 0]).collect()
    }

    fn heard(loud: f32) -> Vec<f32> {
        let (mut ear, mut all) = (Ear::default(), Vec::new());
        for block in tone(loud, 48000 * 4).chunks(1024) {
            ear.hear(block);
            let mut out = vec![0.0; 349];
            ear.give(16364.0, &mut out);
            all.extend(out);
        }
        all
    }

    #[test]
    fn soft_and_loud_come_out_alike_and_in_tune() {
        for loud in [0.05, 0.1, 0.4, 1.0] {
            let out = &heard(loud)[16364 * 3..];
            let peak = out.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!((0.2..0.5).contains(&peak), "{loud}: {peak}");
            let rises = out.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count() as f64 / (out.len() as f64 / 16364.0);
            assert!((rises - 440.0).abs() < 8.0, "{rises}");
        }
    }

    #[test]
    fn a_quiet_room_isnt_made_a_voice() {
        assert!(heard(0.005).iter().all(|v| v.abs() < LOUD / 8.0));
        let mut out = [1.0; 64];
        Ear::default().give(16364.0, &mut out);
        assert_eq!(out, [0.0; 64]);
    }

    #[test]
    fn it_never_falls_far_behind() {
        let mut ear = Ear::default();
        for block in tone(0.2, 48000 * 5).chunks(1024) { ear.hear(block); }
        assert!(ear.heard.len() <= MOST);
    }
}
