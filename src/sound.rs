//! the title's sound on the Switch's output: Zakuro's own queue and time stretching (crates/zakuro/src/audio.rs, whose
//! output goes thru a library the Switch hasn't), played by a thread that hands libnx a buffer at a time

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

extern "C" {
    /// the output's rate, 0 when it won't open
    fn nx_sound_open() -> u32;
    /// waits for room, then plays that many left and right pairs, at most BLOCK
    fn nx_sound_play(samples: *const i16, frames: u32);
    fn nx_sound_close();
}

/// what goes out at a time, about 11 ms
const BLOCK: usize = 512;

/// how much sound to keep waiting, in the console's samples, about 94 ms
/// more rides out uneven frames, less answers sooner
const TARGET: usize = 3072;
/// how much a queue that ran dry waits for before it plays again
const RESUME: usize = TARGET / 4;
/// the queue only stretches sound once it's down to this, about 47 ms
/// every stretch splices the sound, so smaller shortfalls are left to DRIFT
const STRETCH_BELOW: usize = TARGET / 2;
/// how much faster or slower than the rates say playback may go to keep the queue near its target, too little to hear
const DRIFT: f64 = 0.005;

/// the console's samples waiting to be played
struct Queue {
    samples: VecDeque<[f32; 2]>,
    /// how far the output is between the first two samples
    fraction: f64,
    /// console samples per output sample
    step: f64,
    /// ran dry, and waits to fill up b4 it plays again
    starved: bool,
    /// the last sample played, it fades out when the queue runs dry instead of stopping short
    last: [f32; 2],
    /// times the queue ran dry
    underruns: u64,
    /// how much a queue that ran dry waits for before it plays again
    refill: usize,
}

impl Queue {
    fn new(step: f64) -> Queue {
        Queue { samples: VecDeque::new(), fraction: 0.0, step, starved: true, last: [0.0; 2], underruns: 0, refill: RESUME }
    }

    fn take(&mut self, samples: Vec<[f32; 2]>) {
        self.samples.extend(samples);
        // way ahead after a stall on the output side, it drops the oldest instead of lagging behind the picture
        if self.samples.len() > TARGET * 4 {
            let excess = self.samples.len() - TARGET;
            self.samples.drain(..excess);
        }
    }

    /// the next output sample, between two of the console's
    fn next(&mut self) -> [f32; 2] {
        if !self.starved && self.samples.len() < 2 {
            self.starved = true;
            self.underruns += 1;
        }
        if self.starved {
            if self.samples.len() < self.refill {
                self.last = self.last.map(|v| v * 0.995);
                return self.last;
            }
            self.starved = false;
            self.refill = RESUME;
        }
        let (a, b) = (self.samples[0], self.samples[1]);
        let t = self.fraction as f32;
        let out = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        self.last = out;
        // a longer queue plays a little faster, a shorter one slower
        let error = (self.samples.len() as f64 - TARGET as f64) / TARGET as f64;
        self.fraction += self.step * (1.0 + error.clamp(-1.0, 1.0) * DRIFT);
        while self.fraction >= 1.0 && self.samples.len() > 1 {
            self.samples.pop_front();
            self.fraction -= 1.0;
        }
        out
    }
}

/// the pieces of sound stretching moves around (about 16 ms) and how far apart they go out, half of that
const GRAIN: usize = 512;
const HOP: usize = GRAIN / 2;
/// how far a piece may shift (about 4 ms) to line up w/ the one b4
const SEARCH: usize = 128;
/// sound gets at most twice as long
const MOST_STRETCH: f64 = 2.0;

/// time stretching, sound made longer w/o its pitch changing, for when the emulation falls behind and the queue would run dry
/// overlapping pieces of it go out further apart than they came in, each shifted to line up w/ the one b4, that's WSOLA
struct Stretch {
    /// what came in and hasn't gone out yet
    input: Vec<[f32; 2]>,
    /// where in input the next piece is due
    position: f64,
    /// where the last piece came from, none before the first
    last: Option<usize>,
    /// the last piece's second half, the next one's first adds to it
    tail: Vec<[f32; 2]>,
    /// how much longer sound comes out, eased toward what the queue asks
    factor: f64,
    window: Vec<f32>,
}

impl Stretch {
    fn new() -> Stretch {
        // a periodic Hann window, whose halves add up to one
        let window = (0..GRAIN).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / GRAIN as f32).cos()).collect();
        Stretch { input: Vec::new(), position: 0.0, last: None, tail: vec![[0.0; 2]; HOP], factor: 1.0, window }
    }

    /// stretches samples by about factor, passing out what's ready
    fn process(&mut self, samples: &[[f32; 2]], factor: f64, out: &mut Vec<[f32; 2]>) {
        self.input.extend_from_slice(samples);
        self.factor += (factor - self.factor) * 0.2;
        // close to not stretching anymore, it stops
        if factor == 1.0 && self.factor < 1.001 {
            self.factor = 1.0;
        }
        let mono = |s: [f32; 2]| s[0] + s[1];
        loop {
            // not stretching, each piece follows on from the last, w/ no search and so no splice
            if let Some(last) = self.last.filter(|_| self.factor == 1.0) {
                self.position = (last + HOP) as f64;
            }
            let due = self.position as usize;
            let natural = self.last.map_or(due, |last| last + HOP);
            if due + SEARCH + GRAIN > self.input.len() || natural + GRAIN > self.input.len() {
                break;
            }
            // the piece around where it's due that most looks like the last one's continuation,
            // which is where it's due when nothing is stretched
            let start = if natural == due {
                due
            } else {
                let template = &self.input[natural..natural + HOP];
                let score = |candidate: usize| {
                    let (mut dot, mut energy) = (0.0f32, 1e-9f32);
                    for (a, &b) in self.input[candidate..candidate + HOP].iter().zip(template) {
                        dot += mono(*a) * mono(b);
                        energy += mono(*a) * mono(*a);
                    }
                    dot / energy.sqrt()
                };
                (due.saturating_sub(SEARCH)..=due + SEARCH)
                    .map(|candidate| (score(candidate), candidate))
                    // a tie, like in silence, goes to the piece nearest the natural one
                    .max_by(|(a, x), (b, y)| a.total_cmp(b).then(natural.abs_diff(*y).cmp(&natural.abs_diff(*x))))
                    .map_or(due, |(_, candidate)| candidate)
            };
            let piece = &self.input[start..start + GRAIN];
            let (first, second) = piece.split_at(HOP);
            let (rising, falling) = self.window.split_at(HOP);
            for ((tail, sample), w) in self.tail.iter_mut().zip(first).zip(rising) {
                out.push([tail[0] + sample[0] * w, tail[1] + sample[1] * w]);
            }
            for ((tail, sample), w) in self.tail.iter_mut().zip(second).zip(falling) {
                *tail = [sample[0] * w, sample[1] * w];
            }
            self.last = Some(start);
            self.position += HOP as f64 / self.factor;
        }
        // what no piece can reach anymore goes
        let used = (self.position as usize).min(self.last.unwrap_or(0)).saturating_sub(SEARCH);
        if used > 0 {
            self.input.drain(..used);
            self.position -= used as f64;
            self.last = self.last.map(|last| last - used);
        }
    }
}

/// what the title played, longer by how far the queue ran down
fn stretched(waiting: usize, stretch: &mut Stretch, samples: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let short = STRETCH_BELOW.saturating_sub(waiting) as f64 / STRETCH_BELOW as f64;
    let mut out = Vec::with_capacity(samples.len() * 2);
    stretch.process(samples, (1.0 + short).min(MOST_STRETCH), &mut out);
    out
}

pub struct Sound {
    queue: Arc<Mutex<Queue>>,
    stretch: Stretch,
    stop: Arc<AtomicBool>,
    player: Option<std::thread::JoinHandle<()>>,
}

impl Sound {
    /// opens the output for sound made at `rate` samples a second
    pub fn open(rate: f64) -> Result<Sound, String> {
        // SAFETY: called once, closed on drop
        let out = unsafe { nx_sound_open() };
        if out == 0 {
            return Err("a saida de som nao abriu".to_owned());
        }
        let queue = Arc::new(Mutex::new(Queue::new(rate / f64::from(out))));
        let stop = Arc::new(AtomicBool::new(false));
        let (from, until) = (queue.clone(), stop.clone());
        let player = std::thread::Builder::new().name("sound".into()).stack_size(128 << 10).spawn(move || {
            let mut block = [[0i16; 2]; BLOCK];
            while !until.load(Ordering::Relaxed) {
                if let Ok(mut queue) = from.lock() {
                    for frame in &mut block {
                        *frame = queue.next().map(|v| (v * 32767.0) as i16);
                    }
                }
                // SAFETY: BLOCK pairs
                unsafe { nx_sound_play(block.as_ptr().cast(), BLOCK as u32) }
            }
        });
        let player = player.map_err(|error| error.to_string())?;
        Ok(Sound { queue, stretch: Stretch::new(), stop, player: Some(player) })
    }

    /// queues what the title played, stretched when the queue runs low so it plays on instead of stopping
    pub fn push(&mut self, samples: &[[i16; 2]]) {
        let samples: Vec<[f32; 2]> = samples.iter().map(|s| s.map(|v| f32::from(v) / 32768.0)).collect();
        // stretching takes a moment, the player isn't kept from the queue for it
        let waiting = self.queue.lock().map_or(0, |queue| queue.samples.len());
        let stretched = stretched(waiting, &mut self.stretch, &samples);
        if let Ok(mut queue) = self.queue.lock() {
            queue.take(stretched);
        }
    }

    /// how many times it ran dry since the last call, and what waits now, in milliseconds
    pub fn state(&self) -> (u64, usize) {
        self.queue.lock().map_or((0, 0), |mut queue| (std::mem::take(&mut queue.underruns), queue.samples.len() * 1000 / 32728))
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(player) = self.player.take() {
            let _ = player.join();
        }
        // SAFETY: nothing plays any more
        unsafe { nx_sound_close() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(at: &mut usize, count: usize) -> Vec<[f32; 2]> {
        (0..count).map(|_| { *at += 1; [(std::f32::consts::TAU * 440.0 * *at as f32 / 32728.0).sin() * 0.5; 2] }).collect()
    }

    /// `ms` between frames, as the game's run; gives what came out after the first second, and how often it ran dry
    fn played(ms: impl Fn(usize) -> f64) -> (Vec<f32>, u64) {
        let (mut queue, mut stretch, mut out) = (Queue::new(32728.498 / 48000.0), Stretch::new(), Vec::new());
        let (mut at, mut time, mut dry) = (0, 0.0, 0);
        for frame in 0..1200 {
            let made = tone(&mut at, 547);
            let more = stretched(queue.samples.len(), &mut stretch, &made);
            queue.take(more);
            time += ms(frame);
            while (out.len() as f64) < time * 48.0 {
                out.extend((0..BLOCK).map(|_| queue.next()[0]));
            }
            if frame == 60 { dry = queue.underruns; }
        }
        (out[48000..].to_vec(), queue.underruns - dry)
    }

    /// a pure tone never jumps further between two samples than its slope, a splice or a gap would
    fn smooth(out: &[f32]) -> f32 {
        out.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn full_speed_is_clean() {
        let (out, dry) = played(|_| 1000.0 / 59.83);
        assert_eq!(dry, 0);
        assert!(smooth(&out) < 0.04, "{}", smooth(&out));
        let rises = out.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count() as f64 / (out.len() as f64 / 48000.0);
        assert!((rises - 440.0).abs() < 5.0, "{rises}");
    }

    #[test]
    fn a_heavy_and_a_light_frame_in_turn() {
        let (out, dry) = played(|frame| if frame % 2 == 0 { 30.0 } else { 4.0 });
        assert_eq!(dry, 0);
        assert!(smooth(&out) < 0.04, "{}", smooth(&out));
    }

    #[test]
    fn at_45_fps_it_plays_on_in_tune() {
        let (out, dry) = played(|_| 1000.0 / 45.0);
        assert_eq!(dry, 0);
        let rises = out.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count() as f64 / (out.len() as f64 / 48000.0);
        assert!((rises - 440.0).abs() < 12.0, "{rises}");
        assert!(smooth(&out) < 0.08, "{}", smooth(&out));
    }
}
