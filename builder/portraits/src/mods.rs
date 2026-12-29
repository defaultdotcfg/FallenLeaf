//! the five layouts the port goes with, made from the title's own: smaller balloons, logo and counter of bells, and windows
//! that come and go at once. The same as tools/mkmod.py w/ 0.6 0.6
use crate::data::{darc, u16_at, u32_at, Files};

const BALLOON: f64 = 0.6;
/// where the title's own notices rest (saving, preparing the town), lower than the speech
const LOW: f32 = -146.0;
const MESSAGES: &str = "Layout/msgWin/msg_win.arc";
const LOGO: &str = "Layout/Title/opng_titl.arc";
const BELLS: &str = "Layout/Menu/time_bel_win.arc";
const CHOICES: [&str; 2] = ["Layout/selWin/slct_win.arc", "Layout/selWin/cmn_slct_win.arc"];

fn f32_at(b: &[u8], at: usize) -> f32 { f32::from_bits(u32_at(b, at)) }
fn put(b: &mut [u8], at: usize, v: f32) { b[at..at + 4].copy_from_slice(&v.to_le_bytes()) }

/// where each file in a darc is, by its last name
fn places(d: &[u8]) -> Vec<(String, usize, usize)> {
    let mut all: Vec<_> = darc(d).into_iter().map(|(name, b)| (name, b.as_ptr() as usize - d.as_ptr() as usize, b.len())).collect();
    all.sort();
    all
}

/// where a layout's pane is
fn pane(d: &[u8], layout: usize, name: &str) -> usize {
    let mut at = layout + u16_at(d, layout + 6) as usize;
    for _ in 0..u16_at(d, layout + 16) {
        let named = d[at + 12..at + 36].split(|&c| c == 0).next().unwrap();
        if [b"pan1", b"pic1", b"txt1", b"wnd1", b"bnd1", b"prt1"].iter().any(|k| d[at..at + 4] == **k) && named == name.as_bytes() { return at; }
        at += u32_at(d, at + 4) as usize;
    }
    panic!("no {name} in the layout")
}

/// a pane made smaller, what sits at the anchor's height stays there
fn shrink(d: &mut [u8], layout: &str, name: &str, scale: f64, anchor: f64) {
    let (_, at, _) = places(d).into_iter().find(|p| p.0 == layout).expect(layout);
    let at = pane(d, at, name);
    let (y, wide, tall) = (f32_at(d, at + 40) as f64, f32_at(d, at + 60) as f64, f32_at(d, at + 64) as f64);
    put(d, at + 40, (y + anchor * (1.0 - scale)) as f32);
    put(d, at + 60, (wide * scale) as f32);
    put(d, at + 64, (tall * scale) as f32);
}

/// each smooth curve of the windows' in and out animations holds its last value
fn freeze(d: &mut [u8]) {
    for (name, start, size) in places(d) {
        if !(name.ends_with(".bclan") && (name.contains("_in") || name.contains("_out"))) { continue; }
        let mut p = start + u16_at(d, start + 6) as usize;
        while p < start + size {
            if &d[p..p + 4] == b"pai1" {
                let (entries, table) = (u16_at(d, p + 14) as usize, u32_at(d, p + 16) as usize);
                for i in 0..entries {
                    let e = p + u32_at(d, p + table + 4 * i) as usize;
                    let balloon = d[e..e + 20].split(|&c| c == 0).next().unwrap() == b"N_win_msg_00";
                    for t in 0..d[e + 20] as usize {
                        let g = e + u32_at(d, e + 24 + 4 * t) as usize;
                        if &d[g..g + 4] != b"CLPA" && &d[g..g + 4] != b"CLVC" { continue; }
                        for j in 0..d[g + 4] as usize {
                            let k = g + u32_at(d, g + 8 + 4 * j) as usize;
                            let (target, curve, keys, at) = (d[k + 1], d[k + 2], u16_at(d, k + 4) as usize, u32_at(d, k + 8) as usize);
                            if curve != 2 { continue; }
                            let mut last = f32_at(d, k + at + 12 * (keys - 1) + 4);
                            // where the balloon rests, and where it waits off the screen, for the smaller size
                            if balloon && target == 1 { last = match last.round() as i32 { -73 if name.ends_with("msg_win_in_hard.bclan") => LOW, -73 => -118.0, -186 => -310.0, other => panic!("the balloon at {other}") }; }
                            for q in 0..keys { put(d, k + at + 12 * q + 4, last); put(d, k + at + 12 * q + 8, 0.0); }
                        }
                    }
                }
            }
            p += u32_at(d, p + 4) as usize;
        }
    }
}

/// all five one after another: how long its name is, the name, its size, itself
pub fn pack(files: &mut Files) -> Vec<u8> {
    let mut out = Vec::new();
    for name in [MESSAGES, LOGO, BELLS, CHOICES[0], CHOICES[1]] {
        let mut d = files.get(name).unwrap();
        match name {
            MESSAGES => { shrink(&mut d, "msg_win.bclyt", "N_win_msg", BALLOON, 0.0); freeze(&mut d) }
            LOGO => shrink(&mut d, "opng_titl_logo.bclyt", "RootPane", 0.6, 112.0),
            BELLS => shrink(&mut d, "time_bel_win.bclyt", "N_bell", 0.7, 0.0),
            _ => freeze(&mut d),
        }
        out.push(name.len() as u8);
        out.extend(name.bytes());
        out.extend((d.len() as u32).to_le_bytes());
        out.extend(d);
    }
    out
}
