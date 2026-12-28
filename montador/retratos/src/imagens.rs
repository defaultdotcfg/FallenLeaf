//! looks.bin and wear.bin out of the captures: what the launcher's editor lays over each other
use std::collections::HashMap;

/// the captures' width and height, and the looks' part of them
pub const WIDE: usize = 300;
const N: usize = 216;
const AT: (usize, usize) = (42, 4);

type Pic = Vec<[i32; 3]>;
/// each capture by name, WIDE across, 240 rows of it or all WIDE
pub type Shots = HashMap<String, Vec<u8>>;

fn looks(shots: &Shots, name: &str) -> Pic {
    let p = shots.get(name).unwrap_or_else(|| panic!("no {name}"));
    (0..N * N).map(|i| { let at = ((i / N + AT.1) * WIDE + i % N + AT.0) * 3; [0, 1, 2].map(|c| p[at + c] as i32) }).collect()
}
fn all(shots: &Shots, name: &str) -> Pic {
    let p = shots.get(name).unwrap_or_else(|| panic!("no {name}"));
    p.chunks_exact(3).map(|c| [c[0] as i32, c[1] as i32, c[2] as i32]).collect()
}
fn minus(a: &Pic, b: &Pic) -> Pic { a.iter().zip(b).map(|(a, b)| [0, 1, 2].map(|c| a[c] - b[c])).collect() }

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() { return 0.0; }
    v.sort_by(f64::total_cmp);
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
}
/// per channel, how far each picture is from lo to hi
fn share(pics: &[Pic], lo: &Pic, hi: &Pic) -> Vec<[f64; 3]> {
    let d = minus(hi, lo);
    pics.iter().map(|p| [0, 1, 2].map(|c| {
        let most = d.iter().map(|d| d[c]).max().unwrap() as f64;
        let least = if most > 90.0 { 60.0 } else { most * 0.6 };
        median((0..d.len()).filter(|&i| d[i][c] as f64 > least).map(|i| (p[i][c] - lo[i][c]) as f64 / d[i][c].max(1) as f64).collect())
    })).collect()
}
fn grow(m: &[bool], n: usize) -> Vec<bool> {
    (0..n * n).map(|i| m[i] || i >= n && m[i - n] || i + n < n * n && m[i + n] || i % n > 0 && m[i - 1] || i % n + 1 < n && m[i + 1]).collect()
}
/// left, top, width, height
fn around(m: &[bool], n: usize) -> [usize; 4] {
    let on = || (0..n * n).filter(|&i| m[i]);
    let (x, y) = (on().map(|i| i % n).min().unwrap(), on().map(|i| i / n).min().unwrap());
    [x, y, on().map(|i| i % n).max().unwrap() + 1 - x, on().map(|i| i / n).max().unwrap() + 1 - y]
}
fn cut<T: Copy>(p: &[T], n: usize, [x, y, w, h]: [usize; 4]) -> Vec<T> { (y..y + h).flat_map(|r| p[r * n + x..][..w].iter().copied()).collect() }

fn png(width: usize, bytes: Vec<u8>, colour: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let channels = if colour { 3 } else { 1 };
    let mut encoder = png::Encoder::new(&mut out, width as u32, (bytes.len() / channels / width) as u32);
    encoder.set_color(if colour { png::ColorType::Rgb } else { png::ColorType::Grayscale });
    encoder.set_compression(png::Compression::High);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
    out
}
fn colours(width: usize, pics: &[&Pic]) -> Vec<u8> { png(width, pics.iter().flat_map(|p| p.iter()).flat_map(|p| p.map(|c| c.clamp(0, 255) as u8)).collect(), true) }
fn mask(width: usize, m: &[bool]) -> Vec<u8> { png(width, m.iter().map(|&m| m as u8 * 255).collect(), false) }

fn put(out: &mut Vec<u8>, numbers: impl IntoIterator<Item = usize>) { for n in numbers { out.extend((n as u32).to_le_bytes()); } }
fn finish(mut head: Vec<u8>, parts: Vec<Vec<u8>>) -> Vec<u8> {
    put(&mut head, std::iter::once(parts.len()).chain(parts.iter().map(Vec::len)));
    head.extend(parts.into_iter().flatten());
    head
}

pub fn looks_bin(shots: &Shots) -> Vec<u8> {
    let one = |name: String| looks(shots, &name);
    let hair: Vec<[Pic; 3]> = (0..34).map(|s| ['a', 'b', 't'].map(|k| one(format!("h{s:02}{k}")))).collect();
    let face: Vec<[Pic; 7]> = (0..24).map(|f| ['0', '1', '2', '3', '4', '5', 't'].map(|e| one(format!("f{}{:02}{e}", f / 12, f % 12)))).collect();
    let c: Vec<Pic> = (0..16).map(|i| one(format!("c{i:02}"))).collect();
    let t: Vec<Pic> = (0..16).map(|i| one(format!("t{i:02}"))).collect();
    let mut shares = share(&c, &c[8], &c[7]);
    // darker by as much, turned round so it's a way up
    let up: Vec<Pic> = t.iter().map(|x| minus(&t[0], &minus(x, &t[0]))).collect();
    shares.extend(share(&up, &t[0], &up[15]));
    // where faces differ from each other: only that comes from a face's pictures; clothes differ below
    let moved: Vec<bool> = (0..N * N).map(|i| i / N < 163 && (0..3).any(|c| {
        let of = || face.iter().flat_map(|f| f[..6].iter()).map(|p| p[i][c]);
        of().max().unwrap() - of().min().unwrap() > 14
    })).collect();
    let moved = grow(&moved, N);
    let area = around(&moved, N);
    let mut parts = vec![mask(area[2], &cut(&moved, N, area))];
    parts.extend(hair.iter().map(|[a, b, d]| colours(N, &[a, &minus(b, a), &minus(a, d)])));
    parts.extend(face.iter().map(|f| {
        let mut p: Vec<Pic> = f[..6].iter().map(|p| cut(p, N, area)).collect();
        p.push(cut(&minus(&f[0], &f[6]), N, area));
        colours(area[2], &p.iter().collect::<Vec<_>>())
    }));
    let mut head = b"LOOK".to_vec();
    put(&mut head, std::iter::once(N).chain(area));
    for s in shares { for v in s { head.extend(((v * 256.0).clamp(-512.0, 512.0).round_ties_even() as i16).to_le_bytes()); } }
    finish(head, parts)
}

/// the pieces of each kind, in the order they were taken: tops, bottoms, shoes
pub fn wear_bin(shots: &Shots, order: &[String]) -> Vec<u8> {
    let n = WIDE;
    let base = ['a', 't'].map(|k| all(shots, &format!("p24d9{k}")));
    let mut parts = vec![colours(n, &[&base[0], &minus(&base[0], &base[1])])];
    let mut head = b"WEAR".to_vec();
    put(&mut head, [n, AT.0, AT.1, N]);
    for kind in ['p', 'q', 's'] {
        let list: Vec<[Pic; 2]> = order.iter().filter(|o| o.starts_with(kind) && o.ends_with('a')).map(|o| ['a', 't'].map(|k| all(shots, &format!("{}{k}", &o[..o.len() - 1])))).collect();
        let m: Vec<bool> = (0..n * n).map(|i| list.iter().any(|p| (0..2).any(|k| (0..3).any(|c| (p[k][i][c] - base[k][i][c]).abs() > 10)))).collect();
        let area = around(&m, n);
        parts.push(mask(area[2], &cut(&grow(&m, n), n, area)));
        parts.extend(list.iter().map(|[a, t]| colours(area[2], &[&cut(a, n, area), &cut(&minus(a, t), n, area)])));
        put(&mut head, area.into_iter().chain([list.len()]));
    }
    finish(head, parts)
}
