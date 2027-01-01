//! other cameras outdoors: the GameCube title's, from high up, no sky, straight down on where one walks, and the one this
//! title has in its rooms, that goes all around who walks, w/ the right stick. The title works its camera out anew each frame from a table of places
//! it can be at (and takes up on the left stick for away from it, whichever way it looks), so what's changed is a line of that table

/// the line for walking outdoors: an offset from who walks, the distance, and two angles, 65536 all around: down and about
const OUTDOORS: u32 = 0x0095_1C34;
/// the one for the beach. Down there it's all that counts, and on the ways down it's some of each
const BEACH: u32 = 0x0095_1D24;
/// the line for the low one Up has, which stays: what tells that it's this title's table
const LOW: u32 = 0x0095_1CE8;
type Line = ([f32; 4], [u16; 2]);
const TITLES: Line = ([0.0, 0.0, 32.0, 300.0], [0x2888, 0]);
const TITLES_BEACH: Line = ([0.0, 0.0, 32.0, 335.0], [0x25B0, 0]);
const TITLES_LOW: Line = ([0.0, 30.0, 16.0, 300.0], [0x1B05, 0]);
const CLASSIC: Line = ([0.0, 0.0, -8.0, 380.0], [0x31C7, 0]);
/// the three heights of the rooms' one, as the title has them: up, as one comes in, and down. The first looks down less than
/// in the rooms, there's a horizon to be seen out here
const ROOMS: [Line; 3] = [([0.0, 4.0, 0.0, 260.0], [0x0C00, 0]), ([0.0, 16.0, 0.0, 330.0], [0x18E3, 0]), ([0.0, 0.0, 0.0, 415.0], [0x2E38, 0])];
/// how far up and down the GameCube title's one can be put, and the frames from one to the other
const TILTS: [f32; 2] = [0x1800 as f32, 0x3A00 as f32];
const TILTING: f32 = 120.0;
/// all the way around in four seconds, and from one height to the next in one
const SPEED: f32 = 65536.0 / 240.0;
const RISE: f32 = 1.0 / 60.0;
/// frames it takes from one to the other
const WAY: u32 = 24;
/// the middle of the town, how high one walks on the beach and in the town, how high the camera has to be to look over the rocks
/// between them, and how fast it gets there
const MIDDLE: [f32; 2] = [1792.0, 1536.0];
const ROCKS: [f32; 2] = [40.0, 104.0];
const OVER: f32 = 2.0;
const RAISE: f32 = 1.0 / 40.0;
/// how long Up is held for it, a shorter press is the title's own Up
const HELD: u32 = 24;

fn bytes((place, angles): Line) -> [u8; 20] {
    let mut out = [0; 20];
    for (at, value) in place.iter().enumerate() {
        out[at * 4..][..4].copy_from_slice(&value.to_le_bytes());
    }
    out[16..18].copy_from_slice(&angles[0].to_le_bytes());
    out[18..].copy_from_slice(&angles[1].to_le_bytes());
    out
}

fn flat(([a, b, c, d], [down, about]): Line) -> [f32; 6] {
    [a, b, c, d, f32::from(down), f32::from(about)]
}

/// what Up does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Up {
    /// what's held goes to the title as it is
    Through,
    /// kept from it for now
    Kept,
    /// let go of early: the title gets it now
    Late,
    /// the other camera
    Turn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Title,
    Classic,
    Room,
    /// thru the eyes of who walks: that's Rooms', here it's as the title has it for when they don't
    Eyes,
}

impl View {
    pub const ALL: [(View, &'static str); 4] = [(View::Title, "original"), (View::Classic, "classica"), (View::Room, "interna"), (View::Eyes, "olhos")];

    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    pub fn named(name: &str) -> View {
        // (the one that was in its place)
        let name = if name == "livre" { "interna" } else { name };
        Self::ALL.iter().find(|(_, own)| *own == name).map_or(View::Title, |(view, _)| *view)
    }

    fn next(self) -> View {
        Self::ALL[(self as usize + 1) % 4].0
    }
}

#[derive(Default)]
pub struct Camera {
    pub view: View,
    /// how far on the way to the one there is, and what it goes from: offsets and distance, then the angles. Up in the town
    /// and on the beach
    on: u32,
    from: [[f32; 6]; 2],
    now: [[f32; 6]; 2],
    /// how flat the town is laid out, for the rooms' one: seen from the side its roundness has everything lean
    flat: (f32, f32),
    /// the rooms' one: which of its heights, or somewhere between two, and the angle, 65536 all around
    high: f32,
    about: f32,
    /// the GameCube title's one: how much further down than its own it looks
    tilt: f32,
    /// how high the rooms' one has to be at least: down on the beach the town's edge is in the way
    least: f32,
    held: u32,
    /// frames the title still gets a short press for
    late: u32,
    /// down since b4 it could mean anything here
    stray: bool,
}

impl Camera {
    pub fn new(view: View) -> Camera {
        let mut camera = Camera { view, on: WAY, high: 1.0, ..Default::default() };
        camera.now = camera.both();
        camera.flat.1 = f32::from(u8::from(view == View::Room));
        camera
    }

    /// where it's to be up in the town and on the beach: only the title's own differ
    fn both(&self) -> [[f32; 6]; 2] {
        let now = self.wanted();
        [now, if matches!(self.view, View::Title | View::Eyes) { flat(TITLES_BEACH) } else { now }]
    }

    fn wanted(&self) -> [f32; 6] {
        match self.view {
            View::Title | View::Eyes => flat(TITLES),
            View::Classic => {
                let mut now = flat(CLASSIC);
                now[4] += self.tilt;
                now
            }
            View::Room => {
                let high = self.high.max(self.least);
                let below = (high as usize).min(1);
                let (from, to, far) = (flat(ROOMS[below]), flat(ROOMS[below + 1]), high - below as f32);
                let mut now: [f32; 6] = std::array::from_fn(|n| from[n] + (to[n] - from[n]) * far);
                now[5] = self.about;
                now
            }
        }
    }

    pub fn turn(&mut self, view: View) {
        // the shorter way around
        let mut from = self.now;
        for from in &mut from { from[5] = (from[5] + 32768.0).rem_euclid(65536.0) - 32768.0; }
        self.about = if view == View::Room { 0.0 } else { self.about };
        (self.view, self.from, self.on) = (view, from, 0);
        self.flat.0 = self.flat.1;
        if view == View::Room {
            self.high = 1.0;
        }
    }

    /// where the town's one is now, when it's to be seen thru the eyes of who walks and when not
    pub fn town(&self, walking: bool) -> (bool, [f32; 6]) {
        (self.view == View::Eyes && walking, self.now[0])
    }

    /// how flat the town is to be, 0 to 1, and how far the camera is from who walks
    pub fn flat(&self) -> (f32, f32) {
        (self.flat.1, self.now[0][3])
    }

    /// the right stick: all around and up and down w/ the rooms' one, only up and down w/ the GameCube title's
    pub fn look(&mut self, (x, y): (f32, f32)) {
        // finer near the middle
        let curve = |v: f32| v * v.abs().sqrt();
        if self.view == View::Classic {
            let own = f32::from(CLASSIC.1[0]);
            self.tilt = (self.tilt - curve(y) * (TILTS[1] - TILTS[0]) / TILTING).clamp(TILTS[0] - own, TILTS[1] - own);
        }
        if self.view == View::Room {
            self.about = (self.about + curve(x) * SPEED).rem_euclid(65536.0);
            self.high = (self.high - curve(y) * RISE).clamp(0.0, 2.0);
        }
    }

    /// down there the town ends in a wall of rock, and seen from its side low down that's all there is to see. It's towards the
    /// middle of the town, more or less, and up north nearly always
    fn over_the_edge([x, y, z]: [f32; 3], about: f32) -> f32 {
        let (x, z) = (MIDDLE[0] - x, MIDDLE[1] - z);
        let (sin, cos) = (about / 65536.0 * std::f32::consts::TAU).sin_cos();
        let behind = ((x * sin + z * cos) / x.hypot(z).max(1.0)).max(-cos);
        let far = |v: f32| v.clamp(0.0, 1.0);
        OVER * far((ROCKS[1] - y) / (ROCKS[1] - ROCKS[0])) * far((behind + 0.5) / 0.7)
    }

    /// `free`: walking outdoors w/ nothing up that Up picks from
    pub fn up(&mut self, down: bool, free: bool) -> Up {
        if self.late > 0 {
            self.late -= 1;
            return Up::Late;
        }
        if !free && self.held == 0 {
            self.stray = down;
            return Up::Through;
        }
        if self.stray {
            self.stray = down;
            return Up::Through;
        }
        if down {
            self.held += 1;
            if self.held == HELD {
                self.turn(self.view.next());
                return Up::Turn;
            }
            return Up::Kept;
        }
        let short = std::mem::take(&mut self.held);
        if (1..HELD).contains(&short) {
            self.late = 3;
            return Up::Late;
        }
        Up::Through
    }

    /// each frame: the table's line as it should be. A state that's loaded brings the one it was kept w/
    pub fn step(&mut self, read: impl Fn(u32, &mut [u8]), mut write: impl FnMut(u32, &[u8])) {
        let place = [0, 4, 8].map(|at| {
            let mut out = [0; 4];
            read(WALKER + at, &mut out);
            f32::from_le_bytes(out)
        });
        let least = if self.view == View::Room { Self::over_the_edge(place, self.about) } else { 0.0 };
        self.least += (least - self.least).clamp(-RAISE, RAISE);
        self.on = (self.on + 1).min(WAY);
        let far = self.on as f32 / WAY as f32;
        let far = far * far * (3.0 - 2.0 * far);
        let to = self.both();
        self.now = std::array::from_fn(|k| std::array::from_fn(|n| if self.on == WAY { to[k][n] } else { self.from[k][n] + (to[k][n] - self.from[k][n]) * far }));
        let level = f32::from(u8::from(self.view == View::Room));
        self.flat.1 = if self.on == WAY { level } else { self.flat.0 + (level - self.flat.0) * far };
        let line = |[a, b, c, d, down, about]: [f32; 6]| bytes(([a, b, c, d], [down.round() as u16, about.round().rem_euclid(65536.0) as u16]));
        let mut low = [0; 20];
        read(LOW, &mut low);
        // (a table that's been moved or another title's isn't touched)
        if low != bytes(TITLES_LOW) {
            return;
        }
        for (at, line) in [OUTDOORS, BEACH].into_iter().zip(self.now.map(line)) {
            let mut now = [0; 20];
            read(at, &mut now);
            if now != line {
                write(at, &line);
            }
        }
    }
}

/// where the title keeps its camera, what a room's begins w/, and who walks: where they are
const CAMERA: u32 = 0x0095_1884;
const ROOM: u32 = 0x008E_C148;
const WALKER: u32 = 0x0098_66F4;
/// from there: what it looks at, then its offset from that, the two angles and the distance, as they are, and what they go
/// from and to when one of the title's steps is taken. And which of its three heights it's at
const LOOKS_AT: u32 = 0x04;
/// and where the title takes that from in its next turn
const LOOKED_AT: u32 = 0x114;
const LINES: [u32; 3] = [0x10, 0x100, 0x120];
const HEIGHT: u32 = 0x1A9;
/// the lines for the three heights in a room, up, as one comes in, and down
const HEIGHTS: u32 = 0x0095_1C70;
/// the camera's lens: two of a kind next to each other, the camera's own place after them. It's the first that's looked thru
const LENS: u32 = 0x0090_3BE4;
const LENS_EACH: u32 = 0xC8;
const LENS_CAMERA: u32 = 0x190;
const LENS_AT: u32 = 0xA4;
/// how far from the camera that is looked for
const NEAR_BY: u32 = 0x10_0000;
/// all the way around in four seconds, and how much faster it gets each frame
const GAIN: f32 = 14.0;
/// thru the eyes of who walks: how high those are over their feet, how much of the height is seen, what's nearest, and how
/// far up and down they look. A bit slower, it's seen from close up
const EYES: f32 = 36.0;
const WIDE: f32 = 0.96;
const NEAREST: f32 = 9.0;
/// they're ahead of the face, w/ the hair behind, but not so close to where the room ends that a wall would be too near to be
/// seen: left, right, back and front, from the camera's own on
const AHEAD: f32 = 12.0;
const BOUNDS: u32 = 0x158;
/// outdoors what's nearest is a bit further each frame, going round, and tells the renderer which frame's a picture is
const TAGS: u32 = 32;
const TAG: f32 = 0.01;
const APART: f32 = 10.0;
const NODS: [f32; 2] = [-0x2000 as f32, 0x3000 as f32];
/// from the axis to the ground: the street's as measured, six squares of 512 are all the way around the campsite and the town
const STREET: f32 = 838.22;
const CAMP: f32 = 3072.0 / std::f32::consts::TAU;
/// where there's a sky it doesn't go on much further up
const SKY: f32 = -0x1800 as f32;
const NOD: f32 = 150.0;
const EYES_SPEED: f32 = 0.7;
/// and the title's own lens
const TITLES_LENS: (f32, f32) = (50.0, 0.384);
const TITLES_FAR: f32 = 1750.0;
/// all of the table, from the town's line on
const TABLE: u32 = OUTDOORS;
const TABLE_LONG: usize = 0x854;
/// frames the title has the camera to itself once it took it back
const LEFT_ALONE: u32 = 30;
/// frames they walk again after a talk or a menu b4 it's thru their eyes again
const AGAIN: u32 = 30;

/// what's nearest, how far it's seen, how much of the height, that half's sine, cosine and tangent
fn lens((near, high): (f32, f32), far: f32) -> [u8; 24] {
    let half = high / 2.0;
    let mut out = [0; 24];
    for (at, value) in out.chunks_exact_mut(4).zip([near, far, high, half.sin(), half.cos(), half.tan()]) {
        at.copy_from_slice(&value.to_le_bytes());
    }
    out
}

/// the title's camera in the rooms it can be turned in: the right stick has it all around, up and down, and it can be put where
/// the eyes of who walks are
#[derive(Default)]
pub struct Rooms {
    /// the camera this is about, and its lens if there's one
    camera: u32,
    lens: Option<u32>,
    /// it's the port that places it, from the first push of the stick on
    on: bool,
    speed: (f32, f32),
    about: f32,
    /// from the highest of the title's lines, 0, to the lowest, 2, and how far up or down the eyes look
    high: f32,
    nod: f32,
    /// thru the eyes, and how far on the way there it is
    pub eyes: bool,
    way: f32,
    /// how much further around it's to go on the way there
    face: f32,
    pressed: bool,
    /// the title's own: its lens, and its line when the port took over
    glass: [u8; 24],
    home: [u8; 20],
    /// what was last written, it's still there unless the title wants its camera
    wrote: Option<[u8; 20]>,
    /// where it came from, and since when: other places' lines are far from the rooms'
    start: [f32; 6],
    since: u32,
    alone: u32,
    /// where the title takes the line from the table each frame that's where it's written, and how the table was
    rows: Vec<u32>,
    table: Vec<u8>,
    /// it's outdoors, on ground as round as the town's, and how flat that is laid out, and from how far it's seen
    /// it's the town: the camera there is Camera's, only the eyes are this one's
    town: bool,
    /// in places that are neither a room nor the town Up picks one after the other: the title's own camera, the free one, the
    /// eyes. It's kept from one such place to the next
    picked: u8,
    /// outdoors, all of the way thru the eyes: what's nearest in this frame's lens, where the eyes are, left to right and along the
    /// ground, and the way they look, in radians. The title has it all in steps too coarse for something that close
    pub look: Option<[f32; 5]>,
    tag: u32,
    /// where the line without the eyes was last
    base: [f32; 6],
    /// it was thru the eyes when they stopped to walk, and frames till it's that again
    again: Option<u32>,
    wide: bool,
    round: f32,
    level: f32,
    away: f32,
}

/// the same line, as the camera has it: the distance is after the angles there
fn same(a: &[u8; 20], b: &[u8; 20]) -> bool {
    let float = |v: &[u8; 20], at: usize| f32::from_le_bytes(v[at..at + 4].try_into().unwrap());
    let angle = |v: &[u8; 20], at: usize| i16::from_le_bytes([v[at], v[at + 1]]);
    [0, 4, 8, 16].iter().all(|&at| (float(a, at) - float(b, at)).abs() < 0.1) && [12, 14].iter().all(|&at| angle(a, at).wrapping_sub(angle(b, at)).unsigned_abs() < 3)
}

/// a line as it's to be in the table: from there the title turns where to look along w/ the camera, and it's meant as it is
fn behind(line: &[u8; 20]) -> [u8; 20] {
    let float = |at: usize| f32::from_le_bytes(line[at..at + 4].try_into().unwrap());
    let (x, z) = (float(0), float(8));
    let (sin, cos) = (f32::from(u16::from_le_bytes([line[14], line[15]])) * std::f32::consts::TAU / 65536.0).sin_cos();
    let mut out = *line;
    out[..4].copy_from_slice(&(x * cos - z * sin).to_le_bytes());
    out[8..12].copy_from_slice(&(x * sin + z * cos).to_le_bytes());
    out
}

/// from the camera's order to the table's, or back
fn swapped(line: &[u8; 20]) -> [u8; 20] {
    let mut out = *line;
    out[12..16].copy_from_slice(&line[16..20]);
    out[16..20].copy_from_slice(&line[12..16]);
    out
}

/// what's around the camera in memory, from nearest on, a bit more of each block than it's long
fn around(camera: u32) -> impl Iterator<Item = u32> {
    let (first, last) = ((camera & !0xFFFF).saturating_sub(NEAR_BY).max(0x3000_0000), (camera & !0xFFFF) + NEAR_BY);
    let mut blocks: Vec<u32> = (first..last.min(0x3800_0000)).step_by(0x1_0000).collect();
    blocks.sort_by_key(|&at| at.abs_diff(camera));
    blocks.into_iter()
}

impl Rooms {
    /// the pad's cross w/ the four red arrows that the second screen has in those
    pub fn turns(pixels: &[u8]) -> bool {
        const BROWN: [u8; 3] = [148, 105, 66];
        const RED: [u8; 3] = [239, 89, 49];
        let near = |(x, y): (usize, usize), want: [u8; 3]| (0..3).all(|i| pixels[(y * 320 + x) * 4 + i].abs_diff(want[i]) <= 24);
        pixels.len() >= 320 * 240 * 4 && [(13, 186), (28, 171), (43, 186), (28, 200)].into_iter().all(|at| near(at, BROWN)) && [(8, 186), (48, 186)].into_iter().all(|at| near(at, RED))
    }

    /// the lens that's for that camera
    fn find(camera: u32, read: &impl Fn(u32, &mut [u8])) -> Option<u32> {
        let word = |at: u32| { let mut out = [0; 4]; read(at, &mut out); u32::from_le_bytes(out) };
        let mut block = vec![0; 0x1_0000];
        around(camera).find_map(|from| {
            read(from, &mut block);
            let places = block.chunks_exact(4).enumerate().filter(|(_, four)| **four == LENS.to_le_bytes()).map(|(n, _)| from + n as u32 * 4);
            places.into_iter().find(|&at| word(at + LENS_EACH) == LENS && word(at + LENS_CAMERA) == camera).map(|at| at + LENS_AT)
        })
    }

    /// which way who walks looks, 0 is towards the title's camera. What they are has where they are twice in a row, then that
    fn faces(camera: u32, read: &impl Fn(u32, &mut [u8])) -> Option<u16> {
        let mut twice = [0; 24];
        read(WALKER, &mut twice[..12]);
        twice.copy_within(..12, 12);
        let mut block = vec![0; 0x1_0000 + 36];
        around(camera).find_map(|from| {
            read(from, &mut block);
            (0..0x1_0000).step_by(4).filter(|&at| block[at..].starts_with(&twice)).find_map(|at| {
                let half = |n: usize| u16::from_le_bytes([block[at + 24 + n * 2], block[at + 25 + n * 2]]);
                (half(0) == 0 && half(1) == half(4)).then(|| half(1))
            })
        })
    }

    /// it's thru the eyes in the town, or on the way back from there
    pub fn in_town(&self) -> bool {
        self.town
    }

    /// how flat to lay out the place there is and how far the camera is, none in the town and in rooms
    pub fn flat(&self) -> Option<(f32, f32, f32)> {
        (self.wide && self.level > 0.0).then(|| (self.level * self.level * (3.0 - 2.0 * self.level), self.away, self.round))
    }

    /// nothing but what outlasts a place
    fn anew(&mut self) -> Rooms {
        Rooms { table: std::mem::take(&mut self.table), picked: self.picked, ..Default::default() }
    }

    /// the table as the title has it, all but the town's two lines, those are Camera's
    fn put_back(&mut self, read: &impl Fn(u32, &mut [u8]), write: &mut impl FnMut(u32, &[u8])) {
        self.rows.clear();
        let mut now = vec![0; self.table.len()];
        read(TABLE, &mut now);
        for (n, (now, was)) in now.chunks_exact(20).zip(self.table.chunks_exact(20)).enumerate() {
            let at = TABLE + n as u32 * 20;
            if now != was && at != OUTDOORS && at != BEACH {
                write(at, was);
            }
        }
    }

    /// the lens is the title's again, and it's no longer thru the eyes
    fn let_go(&mut self, read: &impl Fn(u32, &mut [u8]), write: &mut impl FnMut(u32, &[u8])) {
        if let Some(at) = self.lens {
            let mut there = [0; 24];
            read(at, &mut there);
            if there != self.glass {
                write(at, &self.glass);
            }
        }
        (self.on, self.eyes, self.way, self.nod, self.face, self.speed) = (false, false, 0.0, 0.0, 0.0, (0.0, 0.0));
    }

    /// each frame: `turns` while one's free to walk, whether they stand, Up on the pad, and the right stick. Whether it has the
    /// stick and Up: in the town only thru the eyes, its camera is the other one's. `town` is that one's, as Camera::town has it
    pub fn step(&mut self, town: (bool, [f32; 6]), turns: bool, stands: bool, up: bool, stick: (f32, f32), read: impl Fn(u32, &mut [u8]), mut write: impl FnMut(u32, &[u8])) -> bool {
        let word = |at: u32| { let mut out = [0; 4]; read(at, &mut out); u32::from_le_bytes(out) };
        let float = |at: u32| f32::from_bits(word(at));
        let raw = |at: u32| -> [u8; 20] { let mut out = [0; 20]; read(at, &mut out); out };
        let line = |raw: &[u8; 20]| -> [f32; 6] {
            let float = |at: usize| f32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
            [float(0), float(4), float(8), float(16), f32::from(i16::from_le_bytes([raw[12], raw[13]])), f32::from(u16::from_le_bytes([raw[14], raw[15]]))]
        };
        self.look = None;
        let camera = word(CAMERA);
        // (a table that's been moved or another title's isn't touched)
        let ours = raw(LOW) == bytes(TITLES_LOW);
        if ours && self.table.is_empty() {
            self.table = vec![0; TABLE_LONG];
            read(TABLE, &mut self.table);
        }
        if !(0x3000_0000..0x3800_0000).contains(&camera) || camera % 4 != 0 || word(camera) != ROOM || !ours {
            if self.camera != 0 {
                if ours { self.put_back(&read, &mut write); }
                *self = self.anew();
            }
            return false;
        }
        let there = raw(camera + LINES[0]);
        if self.camera != camera {
            // the town's too is one of these, on the ways down to the beach somewhere between two lines
            let outside = [OUTDOORS, BEACH].iter().any(|&at| same(&there, &swapped(&raw(at)))) || line(&there)[..3] == TITLES.0[..3];
            // (w/ the title's own Up the town has yet another)
            if !turns || outside != town.0 || outside && !stands {
                return false;
            }
            self.put_back(&read, &mut write);
            let lens_at = Self::find(camera, &read);
            let mut glass = [0; 24];
            if let Some(at) = lens_at { read(at, &mut glass); }
            // a state kept while it was thru the eyes brings that along
            let kept = lens_at.is_some() && f32::from_le_bytes(glass[..4].try_into().unwrap()) < TITLES_LENS.0 * 0.9;
            if kept { glass = lens(TITLES_LENS, TITLES_FAR); }
            // (the campsite doesn't tell where it ends)
            let [left, right] = [0, 4].map(|n| float(camera + BOUNDS + n));
            let wide = outside || left == right || right - left > 1000.0;
            let round = if outside { 0.0 } else if right > left { STREET } else { CAMP };
            *self = Rooms { camera, lens: lens_at, high: 1.0, pressed: up, town: outside, wide, round, rows: if outside { vec![OUTDOORS, BEACH] } else { Vec::new() }, glass, home: raw(camera + LINES[2]), ..self.anew() };
            if kept {
                self.let_go(&read, &mut write);
                if outside {
                    *self = self.anew();
                    return true;
                }
                let row = HEIGHTS + 20;
                self.home = swapped(&raw(row));
                for at in LINES { write(camera + at, &self.home); }
                return true;
            }
        }
        // seen from the side its roundness has everything lean
        let place = self.wide && !self.town;
        let taken = self.wide && !(place && self.picked == 0) && self.wrote.is_some_and(|wrote| same(&wrote, &there) && !same(&wrote, &self.home));
        self.level = (self.level + if taken { 1.0 } else { -1.0 } / WAY as f32).clamp(0.0, 1.0);
        self.away = f32::from_le_bytes(there[16..20].try_into().unwrap()).max(1.0);
        // w/o the tabs they talk to someone, or the room may be on its way out, and what's written then lands in memory the title
        // has given to something else: only at once
        if !turns {
            if self.eyes || self.way > 0.0 {
                self.again = self.eyes.then_some(AGAIN);
                self.let_go(&read, &mut write);
                if self.wrote.is_some_and(|wrote| same(&wrote, &there) && same(&wrote, &raw(camera + LINES[2]))) {
                    for at in LINES { write(camera + at, &self.home); }
                    self.wrote = Some(self.home);
                }
                // (the town's lines are as Camera has them, each frame)
                if !self.rows.is_empty() && !self.town { self.put_back(&read, &mut write); }
            }
            self.again = self.again.map(|_| AGAIN);
            self.speed = (0.0, 0.0);
            self.pressed = up;
            return false;
        }
        if self.lens.is_some_and(|at| word(at - LENS_AT) != LENS || word(at - LENS_AT + LENS_CAMERA) != camera) {
            self.lens = Self::find(camera, &read);
        }
        if let Some(wrote) = self.wrote.filter(|_| self.on) {
            if !same(&wrote, &there) && same(&self.home, &there) && self.rows.is_empty() {
                let home = swapped(&self.home);
                self.rows = (0..TABLE_LONG as u32 / 20).map(|n| TABLE + n * 20).filter(|&at| at != OUTDOORS && at != BEACH && raw(at) == home).collect();
            }
            // the title goes to another of its places
            if self.rows.is_empty() && !(same(&wrote, &there) && same(&wrote, &raw(camera + LINES[2]))) {
                self.let_go(&read, &mut write);
                self.wrote = None;
                self.alone = LEFT_ALONE;
            }
        }
        if self.alone > 0 {
            self.alone -= 1;
            self.pressed = up;
            return true;
        }
        // the table's lines have the distance b4 the angles
        let heights: [[f32; 6]; 3] = std::array::from_fn(|n| {
            let at = HEIGHTS + n as u32 * 20;
            let angles = word(at + 16);
            [float(at), float(at + 4), float(at + 8), float(at + 12), f32::from(angles as i16), 0.0]
        });
        let now = line(&there);
        let pushed = (stick.0.abs() > 0.2 || stick.1.abs() > 0.2) && !(place && self.picked == 0);
        // lying or sitting down it's the room's again
        let pressed = !std::mem::replace(&mut self.pressed, up) && up;
        self.again = self.again.map(|left| left.saturating_sub(1)).filter(|_| stands && !pressed && !self.eyes);
        let ready = self.again == Some(0);
        let picks = place && pressed && stands;
        if picks {
            self.picked = if self.picked == 1 && self.lens.is_none() { 0 } else { (self.picked + 1) % 3 };
            (self.start, self.since) = (self.base, 0);
        }
        let toggled = (self.lens.is_some() || self.eyes) && if self.wide { (if place { self.picked == 2 } else { town.0 } && stands) != self.eyes && (self.eyes || self.again.is_none_or(|left| left == 0)) } else if stands { pressed || ready } else { self.eyes };
        if (pushed && !self.town || toggled || place && self.picked == 1) && !self.on {
            // from where the title has it, between two of its heights or at one
            let down = now[4];
            self.high = if down <= heights[1][4] { (down - heights[0][4]) / (heights[1][4] - heights[0][4]) } else { 1.0 + (down - heights[1][4]) / (heights[2][4] - heights[1][4]) }.clamp(0.0, 2.0);
            (self.on, self.about, self.speed) = (true, now[5], (0.0, 0.0));
            if picks { self.high = 1.0; }
            (self.start, self.since) = (now, 0);
            if !self.wrote.is_some_and(|wrote| same(&wrote, &there)) { self.home = raw(camera + LINES[2]); }
        }
        if toggled {
            self.eyes = !self.eyes;
            self.nod = 0.0;
            // ahead of them, the shorter way around
            let ahead = if self.eyes { Self::faces(camera, &read) } else { None };
            self.face = ahead.map_or(0.0, |ahead| (f32::from(ahead) - self.about).rem_euclid(65536.0) - 32768.0);
            // back in the town it's the way the camera there looks
            if self.town && !self.eyes { self.face = (town.1[5] - self.about + 32768.0).rem_euclid(65536.0) - 32768.0; }
        }
        // to the title's own again, where that is and looks
        let home = place && self.picked == 0;
        if home && picks { self.face = (line(&self.home)[5] - self.about + 32768.0).rem_euclid(65536.0) - 32768.0; }
        if self.town && !self.eyes && self.way == 0.0 && self.again.is_none() {
            self.let_go(&read, &mut write);
            *self = self.anew();
            return false;
        }
        if !self.on {
            return turns;
        }
        // finer near the middle
        let curve = |v: f32| if v.abs() > 0.2 { v * v.abs().sqrt() } else { 0.0 };
        let slow = if self.eyes { EYES_SPEED } else { 1.0 };
        // around who walks it's the camera that goes there, thru the eyes it's what's looked at
        let stick = if home { (0.0, 0.0) } else { stick };
        let to = curve(stick.0) * SPEED * if self.eyes { -slow } else { 1.0 };
        self.speed.0 = if to == 0.0 { self.speed.0 * 0.85 } else { self.speed.0 + (to - self.speed.0).clamp(-GAIN, GAIN) };
        self.speed.1 += (curve(stick.1) - self.speed.1) * 0.2;
        let step = self.face.clamp(-65536.0 / WAY as f32 / 2.0, 65536.0 / WAY as f32 / 2.0);
        self.face -= step;
        self.about = (self.about + self.speed.0 + step).rem_euclid(65536.0);
        if self.eyes {
            self.nod = (self.nod - self.speed.1 * NOD).clamp(if self.wide { SKY } else { NODS[0] }, NODS[1]);
        } else {
            self.high = (self.high - self.speed.1 * RISE * 1.5).clamp(0.0, 2.0);
        }
        self.way = if self.eyes { (self.way + 1.0 / WAY as f32).min(1.0) } else { (self.way - 1.0 / WAY as f32).max(0.0) };
        let below = (self.high as usize).min(1);
        let far = self.high - below as f32;
        let goes = line(&self.home);
        let mut line: [f32; 6] = std::array::from_fn(|n| if home { goes[n] } else { heights[below][n] + (heights[below + 1][n] - heights[below][n]) * far });
        self.since = (self.since + 1).min(WAY);
        let far = self.since as f32 / WAY as f32;
        let far = far * far * (3.0 - 2.0 * far);
        for n in 0..5 { line[n] = if self.town { town.1[n] } else { self.start[n] + (line[n] - self.start[n]) * far }; }
        self.base = line;
        let mix = self.way * self.way * (3.0 - 2.0 * self.way);
        if self.way > 0.0 && self.wide {
            // the title lets them get 16 away from what it looks at b4 that comes along, and it's a jolt when it does: here
            // it's always where they are
            for n in [0, 2] {
                let (walks, looks) = (float(WALKER + n * 4), float(camera + LOOKS_AT + n * 4));
                for at in [LOOKS_AT, LOOKED_AT] { write(camera + at + n * 4, &(looks + (walks - looks) * mix).to_le_bytes()); }
            }
        }
        if self.way > 0.0 {
            // the title doesn't let what it looks at come close to the walls
            let at = |n: u32| float(WALKER + n * 4) - float(camera + LOOKS_AT + n * 4);
            let about = self.about / 65536.0 * std::f32::consts::TAU;
            // (it's from there that they're away)
            let ahead = |n: u32, by: f32| {
                let (walks, ends) = (float(WALKER + n * 4), [0, 4].map(|end| float(camera + BOUNDS + n * 4 + end)));
                let eye = if ends[1] - ends[0] > APART * 2.0 { (walks - by).clamp(ends[0] + APART, ends[1] - APART) } else { walks - by };
                at(n) + eye - walks
            };
            let eyes = [ahead(0, AHEAD * about.sin()), at(1) + EYES, ahead(2, AHEAD * about.cos()), 1.0, self.nod, 0.0];
            line = std::array::from_fn(|n| line[n] + (eyes[n] - line[n]) * mix);
        }
        let mut out = [0; 20];
        for (n, value) in [(0, line[0]), (4, line[1]), (8, line[2]), (16, line[3])] {
            out[n..n + 4].copy_from_slice(&value.to_le_bytes());
        }
        out[12..14].copy_from_slice(&(line[4].round() as i16).to_le_bytes());
        out[14..16].copy_from_slice(&(self.about.round().rem_euclid(65536.0) as u16).to_le_bytes());
        self.tag = (self.tag + 1) % TAGS;
        let nearest = if self.wide && self.way == 1.0 { NEAREST + self.tag as f32 * TAG } else { NEAREST };
        if self.wide && self.way == 1.0 && self.level == 1.0 && self.lens.is_some() {
            let [about, down] = [self.about, line[4]].map(|angle| angle / 65536.0 * std::f32::consts::TAU);
            let from = down.cos() * line[3];
            self.look = Some([nearest, float(camera + LOOKS_AT) + line[0] + about.sin() * from, float(camera + LOOKS_AT + 8) + line[2] + about.cos() * from, about, down]);
        }
        for at in LINES {
            write(camera + at, &out);
        }
        for &at in &self.rows {
            write(at, &swapped(&behind(&out)));
        }
        self.wrote = Some(out);
        write(camera + HEIGHT, &[self.high.round() as u8]);
        if let Some(at) = self.lens {
            let mix = |a: f32, b: f32| a + (b - a) * mix;
            let own = |at: usize| f32::from_le_bytes(self.glass[at..at + 4].try_into().unwrap());
            let made = if self.way > 0.0 { lens((mix(own(0), nearest), mix(own(8), WIDE)), own(4)) } else { self.glass };
            let mut there = [0; 24];
            read(at, &mut there);
            if there != made {
                write(at, &made);
            }
        }
        if home && self.since == WAY && self.way == 0.0 && self.face.abs() < 1.0 {
            for at in LINES { write(camera + at, &self.home); }
            self.wrote = Some(self.home);
            self.let_go(&read, &mut write);
            self.put_back(&read, &mut write);
            return turns;
        }
        // still, it's the title's again
        self.on = place || pushed && !self.town || self.eyes || self.way > 0.0 || self.speed.0.abs() > 4.0 || self.speed.1.abs() > 0.01;
        turns
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_short_up_is_the_titles_and_a_long_one_turns() {
        let mut camera = Camera::new(View::Title);
        assert_eq!(camera.up(true, true), Up::Kept);
        assert_eq!((0..5).map(|_| camera.up(false, true)).collect::<Vec<_>>(), [Up::Late, Up::Late, Up::Late, Up::Late, Up::Through]);
        let all: Vec<Up> = (0..60).map(|_| camera.up(true, true)).collect();
        assert_eq!(all.iter().filter(|&&up| up == Up::Turn).count(), 1);
        assert!(camera.view == View::Classic && !all.contains(&Up::Through));
        assert_eq!(camera.up(false, true), Up::Through);
    }

    #[test]
    fn in_a_menu_up_is_the_titles_at_once_and_stays_so_till_let_go() {
        let mut camera = Camera::new(View::Title);
        assert_eq!(camera.up(true, false), Up::Through);
        assert!((0..60).all(|_| camera.up(true, true) == Up::Through));
        assert_eq!(camera.up(false, true), Up::Through);
        assert_eq!(camera.up(true, true), Up::Kept);
    }

    fn at(line: u32) -> usize {
        [OUTDOORS, LOW, BEACH].iter().position(|&own| own == line).unwrap()
    }

    #[test]
    fn the_lines_go_there_and_back_to_the_very_bytes() {
        let own = [bytes(TITLES), bytes(TITLES_LOW), bytes(TITLES_BEACH)];
        let memory = RefCell::new(own);
        let mut camera = Camera::new(View::Title);
        let run = |camera: &mut Camera| {
            for _ in 0..40 {
                camera.step(|line, out| if out.len() == 4 { out.copy_from_slice(&112f32.to_le_bytes()) } else { out.copy_from_slice(&memory.borrow()[at(line)]) }, |line, new| memory.borrow_mut()[at(line)].copy_from_slice(new));
            }
            *memory.borrow()
        };
        assert_eq!(run(&mut camera), own);
        camera.turn(View::Classic);
        assert_eq!(run(&mut camera), [bytes(CLASSIC), own[1], bytes(CLASSIC)]);
        camera.turn(View::Room);
        for _ in 0..30 {
            camera.look((1.0, -1.0));
        }
        let free = run(&mut camera);
        assert!(free[0][18..] == [0, 0x20] && free[1] == own[1] && free[2] == free[0], "{free:x?}");
        assert_eq!(camera.flat().0, 1.0);
        camera.turn(View::Title);
        assert_eq!(run(&mut camera), own);
        assert_eq!(camera.flat(), (0.0, 300.0));
    }

    #[test]
    fn the_right_stick_tilts_the_classic_one_and_never_turns_it() {
        let mut camera = Camera::new(View::Classic);
        let own = camera.wanted();
        camera.look((1.0, 0.0));
        assert_eq!(camera.wanted(), own);
        for (y, end) in [(1.0, TILTS[0]), (-1.0, TILTS[1])] {
            for _ in 0..200 { camera.look((0.7, y)); }
            let now = camera.wanted();
            assert!((now[4] - end).abs() < 1.0 && now[5] == 0.0 && now[..4] == own[..4], "{now:?}");
        }
        // it's kept while others are on
        for view in [View::Title, View::Classic] { camera.turn(view); }
        assert!((camera.wanted()[4] - TILTS[1]).abs() < 1.0);
    }

    /// a room's camera as the title keeps it, and its lens a bit b4 it
    fn room() -> std::collections::HashMap<u32, u8> {
        const HERE: u32 = 0x32F7_A260;
        let mut memory = std::collections::HashMap::new();
        let mut put = |at: u32, all: &[u8]| all.iter().enumerate().for_each(|(n, &byte)| { memory.insert(at + n as u32, byte); });
        put(CAMERA, &HERE.to_le_bytes());
        put(HERE, &ROOM.to_le_bytes());
        put(LOW, &bytes(TITLES_LOW));
        let lines = [([0.0, 4.0, 0.0, 260.0], [0x13E9, 0]), ([0.0, 16.0, 0.0, 330.0], [0x18E3, 0]), ([0.0, 0.0, 0.0, 415.0], [0x2E38, 0])];
        for (n, one) in lines.into_iter().enumerate() {
            put(HEIGHTS + n as u32 * 20, &bytes(one));
        }
        for at in LINES {
            put(HERE + at + 4, &16f32.to_le_bytes());
            put(HERE + at + 12, &[0xE3, 0x18, 0, 0]);
            put(HERE + at + 16, &330f32.to_le_bytes());
        }
        for (n, end) in [-200f32, 700.0, -200.0, 700.0].into_iter().enumerate() { put(HERE + BOUNDS + n as u32 * 4, &end.to_le_bytes()); }
        // who walks is next to a wall
        for (n, (walks, looks)) in [(305f32, 289f32), (0.0, 32.0), (373.0, 373.0)].into_iter().enumerate() {
            put(WALKER + n as u32 * 4, &walks.to_le_bytes());
            put(HERE + LOOKS_AT + n as u32 * 4, &looks.to_le_bytes());
        }
        let near = HERE - 0x848C;
        put(near, &LENS.to_le_bytes());
        put(near + LENS_EACH, &LENS.to_le_bytes());
        put(near + LENS_CAMERA, &HERE.to_le_bytes());
        put(near + LENS_AT, &lens(TITLES_LENS, TITLES_FAR));
        // who walks looks to the left
        for (n, at) in [305f32, 0.0, 373.0, 305.0, 0.0, 373.0].into_iter().enumerate() {
            put(HERE - 0xA464 + n as u32 * 4, &at.to_le_bytes());
        }
        put(HERE - 0xA464 + 24, &[0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0xC0, 0, 0]);
        memory
    }

    #[test]
    fn a_room_is_looked_around_in_w_the_stick() {
        let memory = RefCell::new(room());
        let here = 0x32F7_A260;
        let read = |at: u32, out: &mut [u8]| { let memory = memory.borrow(); out.iter_mut().enumerate().for_each(|(n, byte)| *byte = *memory.get(&(at + n as u32)).unwrap_or(&0)) };
        let float = |at: u32| { let mut four = [0; 4]; read(at, &mut four); f32::from_le_bytes(four) };
        let about = |at: u32| { let mut two = [0; 2]; read(here + at + 14, &mut two); u16::from_le_bytes(two) };
        let mut rooms = Rooms::default();
        let stands = std::cell::Cell::new(true);
        let mut run = |turns: bool, up: bool, stick: (f32, f32), frames: u32| (0..frames).filter(|_| rooms.step((false, [0.0; 6]), turns, stands.get(), up, stick, read, |at, new| new.iter().enumerate().for_each(|(n, &byte)| { memory.borrow_mut().insert(at + n as u32, byte); }))).count() as u32;
        // the pad is never the title's in such a room, and what isn't touched stays
        let was = memory.borrow().clone();
        assert_eq!((run(true, false, (0.0, 0.0), 20), run(false, false, (0.0, 0.0), 5)), (20, 0));
        assert!(*memory.borrow() == was);
        // once around and more
        run(true, false, (1.0, 0.0), 100);
        assert!(LINES.iter().all(|&at| about(at) == about(LINES[0])) && (20_000..28_000).contains(&about(LINES[0])), "{}", about(LINES[0]));
        run(true, false, (0.0, 0.0), 60);
        let stays = about(LINES[0]);
        run(true, false, (0.0, 0.0), 10);
        assert_eq!(about(LINES[0]), stays);
        // to the highest and to the lowest, never past them
        run(true, false, (0.0, 1.0), 120);
        assert_eq!((float(here + 0x20), memory.borrow()[&(here + HEIGHT)]), (260.0, 0));
        run(true, false, (0.0, -1.0), 200);
        assert_eq!((float(here + 0x20), memory.borrow()[&(here + HEIGHT)]), (415.0, 2));
        // up: thru the eyes, right where who walks is, wall or not. Held it's the same press
        run(true, true, (0.0, 0.0), 60);
        let near = here - 0x848C + LENS_AT;
        assert_eq!((float(here + 0x20), float(here + 0x10), float(here + 0x14), float(near)), (1.0, 16.0 - AHEAD, EYES - 32.0, NEAREST));
        // and the way they look
        assert_eq!(about(LINES[0]), 0x4000);
        // a talk or a menu has the camera as the title had it at once, and once they walk again it's thru the eyes again
        assert_eq!(run(false, false, (1.0, 1.0), 1), 0);
        let mut there = [0; 24];
        read(near, &mut there);
        assert_eq!((float(here + 0x20), there), (330.0, lens(TITLES_LENS, TITLES_FAR)));
        let was = memory.borrow().clone();
        run(false, false, (1.0, 1.0), 30);
        assert!(*memory.borrow() == was);
        run(true, false, (0.0, 0.0), AGAIN - 2);
        assert_eq!(float(here + 0x20), 330.0);
        run(true, false, (0.0, 0.0), 40);
        assert_eq!((float(here + 0x20), about(LINES[0])), (1.0, 0x4000));
        // to the right is to the right
        run(true, false, (0.5, 0.0), 10);
        assert!(about(LINES[0]) < 0x4000);
        run(true, false, (0.0, 0.0), 60);
        // and back
        run(true, false, (0.0, 0.0), 1);
        run(true, true, (0.0, 0.0), 60);
        let mut there = [0; 24];
        read(near, &mut there);
        assert_eq!((float(here + 0x20), there), (330.0, lens(TITLES_LENS, TITLES_FAR)));
        // lying down it's the room's again, and Up does nothing
        let far = || float(here + 0x20);
        run(true, false, (0.0, 0.0), 1);
        run(true, true, (0.0, 0.0), 60);
        assert_eq!(far(), 1.0);
        stands.set(false);
        run(true, false, (0.0, 0.0), 60);
        assert_eq!(far(), 330.0);
        run(true, true, (0.0, 0.0), 60);
        assert_eq!(far(), 330.0);
        stands.set(true);
        // next to where the room ends they aren't as far ahead
        run(true, false, (0.0, 0.0), 1);
        run(true, true, (0.0, 0.0), 60);
        [192f32, 308.0, 288.0, 448.0].into_iter().enumerate().for_each(|(n, end)| end.to_le_bytes().into_iter().enumerate().for_each(|(i, byte)| { memory.borrow_mut().insert(here + BOUNDS + (n * 4 + i) as u32, byte); }));
        run(true, false, (0.0, 0.0), 1);
        run(true, false, (1.0, 0.0), 120);
        assert!(float(here + 0x10) <= 298.0 - 289.0 + 0.001, "{}", float(here + 0x10));
        // another room's camera is another one
        run(true, false, (0.0, 0.0), 1);
        run(true, true, (0.0, 0.0), 60);
        memory.borrow_mut().insert(CAMERA + 3, 0);
        assert_eq!(run(true, false, (0.0, 0.0), 1), 0);
        // and a state kept thru the eyes comes back w/ the title's own lens
        *memory.borrow_mut() = room();
        lens((NEAREST, WIDE), TITLES_FAR).into_iter().enumerate().for_each(|(n, byte)| { memory.borrow_mut().insert(near + n as u32, byte); });
        run(true, false, (0.0, 0.0), 2);
        assert_eq!((float(near), float(here + 0x20)), (50.0, 330.0));
    }

    #[test]
    fn another_table_isnt_touched() {
        let mut camera = Camera::new(View::Room);
        camera.step(|_, out| out.fill(7), |_, _| panic!("written"));
    }

    type Memory = RefCell<std::collections::HashMap<u32, u8>>;

    fn put(memory: &Memory, at: u32, all: &[u8]) {
        all.iter().enumerate().for_each(|(n, &byte)| { memory.borrow_mut().insert(at + n as u32, byte); });
    }

    fn get<const N: usize>(memory: &Memory, at: u32) -> [u8; N] {
        std::array::from_fn(|n| *memory.borrow().get(&(at + n as u32)).unwrap_or(&0))
    }

    fn step(rooms: &mut Rooms, memory: &Memory, town: (bool, [f32; 6]), turns: bool, up: bool, stick: (f32, f32)) -> bool {
        rooms.step(town, turns, true, up, stick, |at, out| out.iter_mut().enumerate().for_each(|(n, byte)| *byte = get::<1>(memory, at + n as u32)[0]), |at, new| put(memory, at, new))
    }

    #[test]
    fn where_the_title_reads_the_table_its_turned_there_and_the_table_is_put_back() {
        const HERE: u32 = 0x32F7_A260;
        const ROW: u32 = 0x0095_238C;
        let memory = RefCell::new(room());
        let own = bytes(([0.0, 0.0, 10.0, 300.0], [0x2666, 0]));
        for at in [ROW, ROW + 0xA0] { put(&memory, at, &own); }
        // each frame the title has it from there, w/ where to look turned along
        let title = || {
            let row: [u8; 20] = get(&memory, ROW);
            let mut line = swapped(&row);
            let float = |at: usize| f32::from_le_bytes(line[at..at + 4].try_into().unwrap());
            let (x, z) = (float(0), float(8));
            let (sin, cos) = (f32::from(u16::from_le_bytes([line[14], line[15]])) * std::f32::consts::TAU / 65536.0).sin_cos();
            line[..4].copy_from_slice(&(x * cos + z * sin).to_le_bytes());
            line[8..12].copy_from_slice(&(z * cos - x * sin).to_le_bytes());
            for at in LINES { put(&memory, HERE + at, &line); }
        };
        title();
        let table: [u8; TABLE_LONG] = get(&memory, TABLE);
        // (the campsite doesn't tell where it ends)
        put(&memory, HERE + BOUNDS, &[0; 16]);
        let mut rooms = Rooms::default();
        // the title's own till it's asked for another, whatever the stick does
        for _ in 0..40 { step(&mut rooms, &memory, (false, [0.0; 6]), true, false, (1.0, 1.0)); title(); }
        assert!(get::<TABLE_LONG>(&memory, TABLE) == table && rooms.flat().is_none());
        for n in 0..90 {
            assert!(step(&mut rooms, &memory, (false, [0.0; 6]), true, n == 1 || n == 3, (0.0, 0.0)));
            let wrote: [u8; 20] = get(&memory, HERE + LINES[0]);
            title();
            // (its first frame there's still the title's)
            assert!(n < 6 || same(&wrote, &get(&memory, HERE + LINES[0])), "{n}");
        }
        assert!(f32::from_le_bytes(get(&memory, HERE + 0x20)) == 1.0 && get::<TABLE_LONG>(&memory, TABLE) != table);
        // what's looked at is right where they are
        assert_eq!(get::<4>(&memory, HERE + LOOKS_AT), get::<4>(&memory, WALKER));
        // the third is the title's own again, table and lens and all
        for n in 0..90 { step(&mut rooms, &memory, (false, [0.0; 6]), true, n == 3, (0.0, 0.0)); title(); }
        assert!(get::<TABLE_LONG>(&memory, TABLE) == table && rooms.flat().is_none());
        assert_eq!((get::<24>(&memory, HERE - 0x848C + LENS_AT), f32::from_le_bytes(get(&memory, HERE + 0x20))), (lens(TITLES_LENS, TITLES_FAR), 300.0));
        // the free one, and then another place's camera
        for n in 0..60 { step(&mut rooms, &memory, (false, [0.0; 6]), true, n == 3, (0.0, 0.0)); title(); }
        assert!(get::<TABLE_LONG>(&memory, TABLE) != table && rooms.flat().is_some());
        put(&memory, CAMERA, &[0; 4]);
        step(&mut rooms, &memory, (false, [0.0; 6]), true, false, (0.0, 0.0));
        assert!(get::<TABLE_LONG>(&memory, TABLE) == table);
    }

    #[test]
    fn in_the_town_only_the_eyes_are_its_own() {
        const HERE: u32 = 0x32F7_A260;
        let memory = RefCell::new(room());
        put(&memory, OUTDOORS, &bytes(TITLES));
        put(&memory, BEACH, &bytes(TITLES_BEACH));
        for at in LINES { put(&memory, HERE + at, &swapped(&bytes(TITLES))); }
        let mut rooms = Rooms::default();
        let was = memory.borrow().clone();
        let now = flat(TITLES);
        // neither Up nor the stick, w/ or w/o a map on the second screen
        for turns in [false, true] {
            assert!(!(0..40).any(|n| step(&mut rooms, &memory, (false, now), turns, n > 5, (1.0, 1.0))));
        }
        assert!(*memory.borrow() == was);
        assert!((0..60).all(|_| step(&mut rooms, &memory, (true, now), true, false, (0.0, 0.0))));
        assert!(rooms.in_town() && f32::from_le_bytes(get(&memory, HERE + 0x20)) == 1.0);
        // back to where the town's camera is, w/ its own lens, and then it lets go
        for _ in 0..60 { step(&mut rooms, &memory, (false, now), true, false, (0.0, 0.0)); }
        assert!(!rooms.in_town());
        assert_eq!((get::<24>(&memory, HERE - 0x848C + LENS_AT), f32::from_le_bytes(get(&memory, HERE + 0x20))), (lens(TITLES_LENS, TITLES_FAR), 300.0));
    }

    #[test]
    fn on_the_beach_the_rocks_are_looked_over() {
        // from the sea and up in the town it stays as low as it was, from the town's side it's up high
        assert_eq!([Camera::over_the_edge([1800.0, 32.0, 2300.0], 0.0), Camera::over_the_edge([1800.0, 112.0, 2300.0], 32768.0)], [0.0; 2]);
        assert_eq!(Camera::over_the_edge([1800.0, 32.0, 2300.0], 32768.0), OVER);
    }
}
