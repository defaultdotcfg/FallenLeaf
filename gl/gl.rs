//! painting triangles w/ OpenGL 4.3, first version: the CPU shades, clips and places the vertices like the software path
//! does, raster.frag paints them
//! guest memory gets what the GPU drew back whenever something is about to read it

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glow::HasContext;

use super::{DrawState, Screen, Stencil, StencilOp, Compare};
use crate::blend::LogicOp;
use crate::format::{morton_offset, ColorFormat};
use crate::registers::*;
use crate::{fog, proctex, GpuMemory};
use crate::shader::{glsl, ShaderUnit, Vec4, INPUT_REGISTERS};

/// what a draw's vertices are: placed by the CPU, or the title's inputs for the GPU to shade
pub(super) enum Geometry<'a> {
    Placed { vertices: &'a [Screen], triangles: &'a [u32] },
    Shaded(Shading<'a>),
}

pub(super) struct Shading<'a> {
    pub unit: &'a ShaderUnit,
    pub inputs: Inputs<'a>,
    pub elements: Elements<'a>,
    pub semantics: [u32; 24],
    /// left, bottom, width and height
    pub viewport: (f32, f32, f32, f32),
    /// the face culling register
    pub cull: u32,
    /// the buffer's rows run from the window's top
    pub flip: bool,
}

/// where the shader inputs of each vertex come from
#[derive(Clone, Copy)]
pub(super) enum Inputs<'a> {
    /// every register of each vertex, worked out on the CPU
    Decoded(&'a [[Vec4; INPUT_REGISTERS]]),
    /// the title's arrays, which the GPU decodes
    Raw(&'a RawInputs),
}

/// which vertices make the triangles
#[derive(Clone, Copy)]
pub(super) enum Elements<'a> {
    /// three a triangle
    Triangles(&'a [u32]),
    /// that many vertices, a list, a strip (1) or a fan (2) by the topology, in a row or as the title's index buffer
    /// says: bytes or halfwords (short), less the first vertex, where the arrays start
    Raw { topology: u32, count: usize, indices: Option<(&'a [u8], bool)>, first: u32 },
}

impl Elements<'_> {
    fn count(&self) -> usize {
        match *self {
            Elements::Triangles(indices) => indices.len(),
            Elements::Raw { topology: 1 | 2, count, .. } => if count < 3 { 0 } else { count },
            Elements::Raw { count, .. } => count / 3 * 3,
        }
    }

    pub fn triangles(&self) -> usize {
        match *self {
            Elements::Raw { topology: 1 | 2, count, .. } => count.saturating_sub(2),
            _ => self.count() / 3,
        }
    }
}

/// a draw's vertex arrays as the title has them, from the first vertex the draw uses to the last
#[derive(Default)]
pub(super) struct RawInputs {
    /// each array's addr, length and stride
    pub arrays: Vec<(u32, u32, u32)>,
    /// for each input register the array that gives it, where in its vertex, the PICA's type and how many components
    pub fields: [Option<(u32, u32, u32, u32)>; INPUT_REGISTERS],
    /// what a register reads that no array gives
    pub defaults: [Vec4; INPUT_REGISTERS],
}

/// the arrays a draw can have (12 on the PICA), what registers no array gives come after them
const DEFAULTS_BINDING: u32 = 12;
/// where the defaults lie in the shading block, in words
const DEFAULTS_AT: usize = 96 * 4 + 16 + 4 + 24 + 4 + 4 + 16 * 4;

/// how a vertex array reads its attributes: for each register that's read the binding, the offset, the type and the
/// components, packed
type Format = [u32; INPUT_REGISTERS];

fn attribute(binding: u32, offset: u32, ty: u32, count: u32) -> u32 {
    1 << 31 | binding << 24 | ty << 20 | count << 16 | offset
}

/// a block of a draw and where the ring has it, for the next draw that has the same
#[derive(Default)]
struct Block {
    words: Vec<u32>,
    at: (i32, i32),
    /// the ring's turn it was written in, which holds on to it while it lasts
    turn: u64,
}

impl Block {
    /// SAFETY: as Ring::push
    unsafe fn put(&mut self, ring: &mut Ring, words: &[u32]) -> (i32, i32) {
        if self.turn != ring.turn || self.words != words {
            self.at = ring.push(bytes_of(words));
            self.turn = ring.turn;
            self.words.clear();
            self.words.extend_from_slice(words);
        }
        self.at
    }
}

/// a translated vertex shader's program, its code, where it starts and where its outputs go
type VertexKey = (u64, u32, [u32; 24]);

/// the bytes a vertex program takes in the file that keeps them, ahead of its source
const VERTEX_RECORD: usize = 8 + 4 + 96 + 4;

/// what glow has no names for
struct Pipelines {
    bind: unsafe extern "system" fn(u32),
    stages: unsafe extern "system" fn(u32, u32, u32),
    parameter: unsafe extern "system" fn(u32, u32, i32),
    generate: unsafe extern "system" fn(i32, *mut u32),
    /// programs the driver compiled in runs b4, none till the file is read
    kept: std::cell::RefCell<Option<Kept>>,
}

/// the file of compiled programs: a line that says whose they are, then for each its text's hash, the driver's
/// format, its length and its bytes
struct Kept {
    path: std::path::PathBuf,
    held: HashMap<u128, glow::ProgramBinary>,
    /// not yet in the file
    fresh: Vec<u8>,
    used: u32,
    refused: u32,
    /// each fragment setup's text's hash as this very code writes it, which takes longer to write than to load
    /// the program it stands for, and the file of those
    known: HashMap<[u32; FRAGMENT_CONSTANTS], u128>,
    index: std::path::PathBuf,
    /// spent handing the driver what was kept
    loading: Duration,
}

/// puts bytes on a file's end from a thread of its own: the card may be busy handing over the game's files, and
/// waiting for it here would stop the picture
fn append(path: std::path::PathBuf, bytes: Vec<u8>) {
    let mut writer = WRITER.lock().unwrap_or_else(|held| held.into_inner());
    let writer = writer.get_or_insert_with(|| {
        let (sender, work) = std::sync::mpsc::channel::<(std::path::PathBuf, Vec<u8>)>();
        let thread = std::thread::Builder::new().name("writer".into()).stack_size(256 << 10).spawn(move || {
            while let Ok(first) = work.recv() {
                // all that is waiting, each file opened once
                let mut files = vec![first];
                for (path, bytes) in work.try_iter() {
                    match files.iter_mut().find(|file| file.0 == path) {
                        Some(file) => file.1.extend(bytes),
                        None => files.push((path, bytes)),
                    }
                }
                for (path, bytes) in files {
                    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                        let _ = std::io::Write::write_all(&mut file, &bytes);
                    }
                }
            }
        });
        (sender, thread.ok())
    });
    let _ = writer.0.send((path, bytes));
}

type Writer = (std::sync::mpsc::Sender<(std::path::PathBuf, Vec<u8>)>, Option<std::thread::JoinHandle<()>>);
static WRITER: std::sync::Mutex<Option<Writer>> = std::sync::Mutex::new(None);

/// all that was handed to `append` on the card and its thread gone, b4 the program ends
#[unsafe(no_mangle)]
pub extern "C" fn nx_append_end() {
    let writer = WRITER.lock().unwrap_or_else(|held| held.into_inner()).take();
    if let Some((sender, thread)) = writer {
        drop(sender);
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}

/// the same for what isn't written in Rust
///
/// # Safety
/// a C string and `size` readable bytes
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nx_append(path: *const std::ffi::c_char, bytes: *const u8, size: usize) {
    let path = std::ffi::CStr::from_ptr(path).to_string_lossy().into_owned();
    append(path.into(), std::slice::from_raw_parts(bytes, size).to_vec());
}

const KNOWN_RECORD: usize = FRAGMENT_CONSTANTS * 4 + 16;

/// tells one version of what writes the shaders from another: this file and the shader's own
fn writer() -> [u8; 16] {
    (text_hash(1, include_str!("gl.rs")) ^ text_hash(2, FRAGMENT).rotate_left(1)).to_le_bytes()
}

const KEPT_RECORD: usize = 16 + 4 + 4;

fn text_hash(kind: u32, text: &str) -> u128 {
    // FNV-1a, the same in every build
    let mut hash = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58du128 ^ u128::from(kind);
    for chunk in text.as_bytes().chunks(8) {
        let mut word = [0u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        hash = (hash ^ u128::from(u64::from_le_bytes(word))).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    hash ^ text.len() as u128
}

impl Kept {
    fn open(path: std::path::PathBuf, whose: &str) -> Kept {
        let bytes = std::fs::read(&path).unwrap_or_default();
        let head = format!("{whose}\n");
        let mut held = HashMap::new();
        match bytes.strip_prefix(head.as_bytes()) {
            Some(mut rest) => {
                while rest.len() >= KEPT_RECORD {
                    let word = |at: usize| u32::from_le_bytes([rest[at], rest[at + 1], rest[at + 2], rest[at + 3]]);
                    let (format, length) = (word(16), word(20) as usize);
                    let hash = u128::from_le_bytes(rest[..16].try_into().unwrap());
                    let Some(buffer) = rest.get(KEPT_RECORD..KEPT_RECORD + length) else { break };
                    held.insert(hash, glow::ProgramBinary { buffer: buffer.to_vec(), format });
                    rest = &rest[KEPT_RECORD + length..];
                }
                // cut short by a program that ended while writing: what follows would never be found
                if !rest.is_empty() {
                    let _ = std::fs::write(&path, &bytes[..bytes.len() - rest.len()]);
                }
            }
            None => drop(std::fs::write(&path, head)),
        }
        let index = path.with_extension("index");
        let bytes = std::fs::read(&index).unwrap_or_default();
        let mut known = HashMap::new();
        match bytes.strip_prefix(&writer()[..]) {
            Some(records) => {
                for record in records.chunks_exact(KNOWN_RECORD) {
                    let (setup, hash) = record.split_at(FRAGMENT_CONSTANTS * 4);
                    let setup = std::array::from_fn(|i| u32::from_le_bytes(setup[i * 4..][..4].try_into().unwrap()));
                    known.insert(setup, u128::from_le_bytes(hash.try_into().unwrap()));
                }
                if (bytes.len() - 16) % KNOWN_RECORD != 0 {
                    let _ = std::fs::write(&index, &bytes[..16 + (bytes.len() - 16) / KNOWN_RECORD * KNOWN_RECORD]);
                }
            }
            None => drop(std::fs::write(&index, writer())),
        }
        Kept { path, held, fresh: Vec::new(), used: 0, refused: 0, known, index, loading: Duration::ZERO }
    }

    fn save(&mut self) {
        if !self.fresh.is_empty() {
            append(self.path.clone(), std::mem::take(&mut self.fresh));
        }
    }
}

/// one stage as a program of its own, so each gets compiled once and any two go together
unsafe fn separate(gl: &glow::Context, pipelines: &Pipelines, kind: u32, text: &str) -> Result<glow::Program, String> {
    let mut kept = pipelines.kept.borrow_mut();
    let Some(kept) = kept.as_mut() else { return compiled(gl, pipelines, kind, text, false) };
    let hash = text_hash(kind, text);
    // (setups that differ can come to the same text)
    if let Some(binary) = kept.held.get(&hash) {
        let program = gl.create_program()?;
        (pipelines.parameter)(program.0.get(), 0x8258, 1);
        let at = Instant::now();
        gl.program_binary(program, binary);
        let linked = gl.get_program_link_status(program);
        kept.loading += at.elapsed();
        if linked {
            kept.used += 1;
            return Ok(program);
        }
        kept.refused += 1;
        gl.delete_program(program);
    }
    let program = compiled(gl, pipelines, kind, text, true)?;
    if let Some(binary) = gl.get_program_binary(program).filter(|binary| !binary.buffer.is_empty()) {
        kept.fresh.extend(hash.to_le_bytes());
        kept.fresh.extend(binary.format.to_le_bytes());
        kept.fresh.extend((binary.buffer.len() as u32).to_le_bytes());
        kept.fresh.extend(&binary.buffer);
        // at once, so closing the program half way keeps what was done
        kept.save();
        kept.held.insert(hash, binary);
    }
    Ok(program)
}

/// a fragment setup's program, by the setup alone when it's known and kept
/// `learned` takes what goes in the index
unsafe fn fragment_program(gl: &glow::Context, pipelines: &Pipelines, setup: &[u32; FRAGMENT_CONSTANTS], learned: &mut Vec<u8>) -> Result<glow::Program, String> {
    if let Some(kept) = pipelines.kept.borrow_mut().as_mut() {
        if let Some(binary) = kept.known.get(setup).and_then(|hash| kept.held.get(hash)) {
            let program = gl.create_program()?;
            (pipelines.parameter)(program.0.get(), 0x8258, 1);
            let at = Instant::now();
            gl.program_binary(program, binary);
            let linked = gl.get_program_link_status(program);
            kept.loading += at.elapsed();
            if linked {
                kept.used += 1;
                return Ok(program);
            }
            gl.delete_program(program);
        }
    }
    let text = source(FRAGMENT, Some(setup));
    let program = separate(gl, pipelines, glow::FRAGMENT_SHADER, &text)?;
    if let Some(kept) = pipelines.kept.borrow_mut().as_mut() {
        let hash = text_hash(glow::FRAGMENT_SHADER, &text);
        if kept.known.insert(*setup, hash) != Some(hash) {
            learned.extend(setup.iter().flat_map(|word| word.to_le_bytes()));
            learned.extend(hash.to_le_bytes());
        }
    }
    Ok(program)
}

fn learn(pipelines: &Pipelines, learned: &[u8]) {
    let Some(index) = pipelines.kept.borrow().as_ref().filter(|_| !learned.is_empty()).map(|kept| kept.index.clone()) else { return };
    append(index, learned.to_vec());
}

/// how many of glPolygonOffset's units make up the whole depth range. GL leaves a unit to the driver (one or two of the
/// buffer's steps mostly), so it's drawn w/ and w/o, twice, and read back
unsafe fn depth_offset(gl: &glow::Context, format: u32) -> Option<f32> {
    const FLAT: &str = "#version 430 core
void main() { gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.5, 1.0); }";
    let d16 = format == glow::DEPTH_COMPONENT16;
    let (shader, program) = (gl.create_shader(glow::VERTEX_SHADER).ok()?, gl.create_program().ok()?);
    gl.shader_source(shader, FLAT);
    gl.compile_shader(shader);
    gl.attach_shader(program, shader);
    gl.link_program(program);
    gl.delete_shader(shader);
    let (texture, framebuffer, array) = (gl.create_texture().ok()?, gl.create_framebuffer().ok()?, gl.create_vertex_array().ok()?);
    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_storage_2d(glow::TEXTURE_2D, 1, format, 16, 16);
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
    gl.framebuffer_texture_2d(glow::FRAMEBUFFER, if d16 { glow::DEPTH_ATTACHMENT } else { glow::DEPTH_STENCIL_ATTACHMENT }, glow::TEXTURE_2D, Some(texture), 0);
    gl.draw_buffer(glow::NONE);
    gl.read_buffer(glow::NONE);
    gl.bind_vertex_array(Some(array));
    gl.use_program(Some(program));
    gl.viewport(0, 0, 16, 16);
    gl.depth_range_f32(0.0, 1.0);
    gl.enable(glow::DEPTH_TEST);
    gl.depth_func(glow::ALWAYS);
    gl.depth_mask(true);
    gl.enable(glow::POLYGON_OFFSET_FILL);
    let ready = gl.get_program_link_status(program) && gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
    let base = if d16 { 4096 } else { 1 << 20 };
    let read = [0, base, -base * 3 / 2].map(|units| {
        gl.polygon_offset(0.0, units as f32);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        let mut pixel = [0u8; 4];
        let (part, data) = if d16 { (glow::DEPTH_COMPONENT, glow::UNSIGNED_SHORT) } else { (glow::DEPTH_STENCIL, glow::UNSIGNED_INT_24_8) };
        gl.read_pixels(8, 8, 1, 1, part, data, glow::PixelPackData::Slice(Some(&mut pixel)));
        i64::from(if d16 { u32::from(pixel[0]) | u32::from(pixel[1]) << 8 } else { u32::from_le_bytes(pixel) >> 8 })
    });
    gl.polygon_offset(0.0, 0.0);
    gl.disable(glow::POLYGON_OFFSET_FILL);
    gl.disable(glow::DEPTH_TEST);
    gl.depth_func(glow::LESS);
    gl.use_program(None);
    gl.bind_vertex_array(None);
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    gl.bind_texture(glow::TEXTURE_2D, None);
    gl.delete_program(program);
    gl.delete_framebuffer(framebuffer);
    gl.delete_vertex_array(array);
    gl.delete_texture(texture);
    let (up, down) = (read[1] - read[0], read[0] - read[2]);
    let whole = if d16 { 65535.0 } else { 16_777_215.0 };
    // a unit is a whole number of steps or a plain part of one, both ways
    let good = gl.get_error() == glow::NO_ERROR && ready && up >= i64::from(base) / 4 && (up * 3 - down * 2).abs() <= 5;
    good.then(|| (f64::from(base) * whole / ((up as f64 / f64::from(base) * 4.0).round() / 4.0 * f64::from(base))) as f32)
}

unsafe fn compiled(gl: &glow::Context, pipelines: &Pipelines, kind: u32, text: &str, keep: bool) -> Result<glow::Program, String> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(shader, text);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(log);
    }
    let program = gl.create_program()?;
    // GL_PROGRAM_SEPARABLE
    (pipelines.parameter)(program.0.get(), 0x8258, 1);
    if keep {
        // GL_PROGRAM_BINARY_RETRIEVABLE_HINT
        (pipelines.parameter)(program.0.get(), 0x8257, 1);
    }
    gl.attach_shader(program, shader);
    gl.link_program(program);
    gl.detach_shader(program, shader);
    gl.delete_shader(shader);
    if !gl.get_program_link_status(program) {
        return Err(gl.get_program_info_log(program));
    }
    Ok(program)
}

/// puts another body under a function's first line, where the source has it
fn rewrite(text: &mut String, head: &str, body: &str) {
    let Some(start) = text.find(head) else { return };
    let inside = start + head.len();
    if let Some(end) = text[inside..].find("\n}\n") {
        text.replace_range(inside..inside + end, body);
    }
}

/// less code for the Switch's compiler, which takes seconds over what the translator carries along: the inputs come as
/// vertex attributes, so nothing is left to decode, and zero times anything needs one test, not three.
/// Sources that went thru it already, or thru what it was b4, come out the same
fn slim(mut text: String) -> String {
    if let Some(read) = text.find("vec4 input_register(uint r) {") {
        if let Some(end) = text[read..].find("\n}\n") {
            let start = text.find("uint byte_at(").unwrap_or(read);
            text.replace_range(start..read + end + 3, "");
        }
        let mut inputs = String::new();
        for register in 0..INPUT_REGISTERS {
            let call = format!("= input_register({register}u);");
            if text.contains(&call) {
                text = text.replace(&call, &format!("= in{register};"));
                inputs += &format!("layout(location = {register}) in vec4 in{register};\n");
            }
        }
        if let Some(start) = text.find("layout(std430, binding = 7) readonly buffer Inputs {") {
            if let Some(end) = text[start..].find("};\n") {
                text.replace_range(start..start + end + 3, &inputs);
            }
        }
    }
    // (one that was kept has it as it was then)
    if let (Some(start), Some(main)) = (text.find("vec4 unrolled(vec4 p) {"), text.find("void main() {")) {
        text.replace_range(start..main, UNROLLED);
    }
    // what reads the title's camera can have its town flat
    if text.contains("floats[90") && text.contains("floats[86") && !text.contains("unrolled(") {
        if let (Some(main), Some(_)) = (text.find("void main() {"), text.find(PLACED)) {
            text.insert_str(main, UNROLLED);
            text = text.replacen(PLACED, &format!("    gl_ClipDistance[0] = 1.0;\n    if (pad[1] != 0u) position = unrolled(position);\n{PLACED}"), 1);
            text = text.replacen("out gl_PerVertex { vec4 gl_Position; };", "out gl_PerVertex { vec4 gl_Position; float gl_ClipDistance[1]; };", 1);
        }
    }
    rewrite(&mut text, "float multiply(float a, float b) {\n", "    float product = a * b;\n    return isnan(product) ? 0.0 : product;");
    rewrite(&mut text, "vec4 multiply4(vec4 a, vec4 b) {\n", "    vec4 product = a * b;\n    return mix(product, vec4(0.0), isnan(product));");
    rewrite(&mut text, "float dot3(vec4 a, vec4 b) {\n", "    vec3 product = a.xyz * b.xyz;\n    product = mix(product, vec3(0.0), isnan(product));\n    return product.x + product.y + product.z;");
    rewrite(&mut text, "float dot4(vec4 a, vec4 b) {\n", "    vec4 product = multiply4(a, b);\n    return product.x + product.y + product.z + product.w;");
    text
}

/// where the translator's text has the position done and starts on the screen's pixels
const PLACED: &str = "    if (position.w > 1e-5) {\n        vec2 window = ";

/// the title's towns lie around a cylinder: six squares of 512 all the way around its axis
const TOWN: f64 = 3072.0 / std::f64::consts::TAU;

/// from the clip space back to the title's, the way around the cylinder laid out straight (or just less round) from where
/// the camera looks at, and into the clip space again. See Flat for what's in the attributes, which nothing else reads
const UNROLLED: &str = r#"vec4 unrolled(vec4 p) {
    vec4 world = vec4(dot(uintBitsToFloat(attributes[0]), p), dot(uintBitsToFloat(attributes[1]), p), dot(uintBitsToFloat(attributes[2]), p), 1.0);
    vec4 rest = uintBitsToFloat(attributes[7]);
    vec2 up = rest.xy;
    float town = rest.w;
    vec2 on = vec2(-up.y, up.x);
    float along = atan(dot(world.yz, on), dot(world.yz, up)) * town;
    // what's across the cylinder from there would be both far left and far right: gone from 150 degrees on
    gl_ClipDistance[0] = dot(world.yz, up) + 0.866 * length(world.yz);
    float high = length(world.yz) - town;
    // the title leaves out the squares of the town it takes to be over the horizon, and laid out flat there's none: where the
    // next one isn't there the sea goes on to where it's too far to tell. See Flat::open for what the bits are
    uint open = pad[1] >> 1;
    if (open != 0u && high < -72.0) {
        float much = 750.0 * (1.0 - rest.z * town);
        vec2 corner = vec2(float(open >> 3 & 7u), float(open >> 6 & 7u)) * 512.0;
        float inside = mod(atan(world.z, world.y) * town - corner.y + 256.0, 3072.0) - 256.0;
        if ((open & 1u) != 0u && world.x < corner.x + 4.0) world.x -= much;
        if ((open & 2u) != 0u && world.x > corner.x + 508.0) world.x += much;
        if ((open & 4u) != 0u && inside > 508.0) along += much;
    }
    float turn = along * rest.z;
    float half_turn = turn * 0.5;
    float a = abs(turn) < 1e-3 ? 1.0 : sin(turn) / turn;
    float b = abs(half_turn) < 1e-3 ? 1.0 : sin(half_turn) / half_turn;
    world.yz = up * (town + high * cos(turn) - along * half_turn * b * b) + on * (along * a + high * sin(turn));
    return vec4(dot(uintBitsToFloat(attributes[3]), world), dot(uintBitsToFloat(attributes[4]), world), dot(uintBitsToFloat(attributes[5]), world), dot(uintBitsToFloat(attributes[6]), world));
}

"#;

/// the camera of the draws right now, and what lays the town out flat for it
#[derive(Default)]
struct Flat {
    /// how flat, 0 is the title's own, and how far away the camera is from what it looks at
    much: f32,
    away: f32,
    /// pictures the town is still taken to be there for, and how round another place is: the street and the campsite, 0 for none
    town: u32,
    round: f32,
    /// the town's squares drawn in this picture and in the one b4, a bit each, eight to a row
    squares: [u64; 2],
    camera: Vec<[f32; 4]>,
    words: Option<[u32; 32]>,
    /// cameras the port knows better than the title tells, the last few frames': see exact
    looks: std::collections::VecDeque<[f32; 5]>,
}

impl Flat {
    fn of(&mut self, floats: &[[f32; 4]]) -> Option<&[u32; 32]> {
        let (camera, own) = (&floats[86..93], &floats[25..28]);
        // only the town has squares of ground turned by sixths about its axis. On the ones right across from the first nothing
        // else may be in sight, and those are upside down: nothing is in a room
        let sixth = |v: f32, to: f32| (v.abs() - to).abs() < 1e-3;
        if own[1][3] == 0.0 && own[2][3] == 0.0 && own[0][0] == 1.0 && own[0][3] % 256.0 == 0.0 && (sixth(own[1][1], 0.5) && sixth(own[1][2], 0.866_025_4) || (own[1][1] + 1.0).abs() < 1e-3 && own[1][2].abs() < 1e-3) {
            self.town = 20;
        }
        // the street and the campsite are as round, w/ their ground in one piece: what's told is that it's one of those
        if self.round > 0.0 {
            self.town = 20;
        }
        if self.much == 0.0 || self.town == 0 {
            return None;
        }
        // two huge squares the title keeps under the ground: they've corners only, which would come up thru it
        let size = own[1][0] * own[1][0] + own[1][1] * own[1][1] + own[1][2] * own[1][2];
        if size > 400.0 {
            return None;
        }
        // the sky goes along w/ the camera, 1250 and 1700 ahead of it; what's placed by its corners sits at the axis
        let eye = |j: usize| -(4..7).map(|k| camera[k][j] * camera[k][3]).sum::<f32>();
        // it stays as the title has it: it's what wipes the last picture away, and turned it wouldn't cover all of the screen
        if (own[1][3], own[2][3]) != (0.0, 0.0) && (0..3).map(|k| (own[k][3] - eye(k)).powi(2)).sum::<f32>() > 1150.0 * 1150.0 {
            return None;
        }
        if self.camera != camera {
            self.camera = camera.to_vec();
            self.words = self.work(camera);
        }
        self.words.as_ref()
    }

    /// what the shader is told of a square of the town: 1, then a bit for each side w/o a next one, west, east and
    /// south, and which it is, its column and its row. Only where there's nothing but the sea that way: the last row's are all
    /// sea, what's beside the others may be a beach, and its foam isn't to go on out there
    fn open(&mut self, floats: &[[f32; 4]]) -> u32 {
        let own = &floats[25..28];
        if self.round > 0.0 || own[0][..3] != [1.0, 0.0, 0.0] || (own[1][3], own[2][3]) != (0.0, 0.0) || own[0][3] % 512.0 != 0.0 || !(0.0..3584.0).contains(&own[0][3]) {
            return 1;
        }
        let row = (-own[1][2]).atan2(own[1][1]) / std::f32::consts::FRAC_PI_3;
        if (row - row.round()).abs() > 1e-2 {
            return 1;
        }
        let (column, row) = ((own[0][3] / 512.0) as u32, (row.round() as i32).rem_euclid(6) as u32);
        self.squares[0] |= 1 << (row * 8 + column);
        let there = |column: Option<u32>, row: Option<u32>| column.zip(row).is_some_and(|(column, row)| (self.squares[0] | self.squares[1]) >> (row * 8 + column) & 1 != 0);
        let sea = [row == 5 || column == 0, row == 5 || column == 6, row == 5];
        let next = [there(column.checked_sub(1), Some(row)), there(Some(column + 1), Some(row)), there(Some(column), Some(row + 1))];
        let sides = (0..3).fold(0, |sides, n| sides | u32::from(sea[n] && !next[n]) << n);
        if sides == 0 { 1 } else { 1 | (sides | column << 3 | row << 6) << 1 }
    }

    /// the pictures of the sky, 1250 and 1700 ahead of the camera, are as large as the title's lens needs, and it's them that
    /// wipe the last picture away. Thru a wider one, the port's for seeing thru one's eyes, they're made to cover it all
    ///
    /// Looking down they go only some of the way along, and what they leave at the bottom keeps the last picture's depth too, so
    /// nothing's drawn there: once there's no sky to be seen (18 degrees down at the top) they're put right across the view
    fn sky(&self, floats: &[[f32; 4]]) -> Option<[[f32; 4]; 3]> {
        const DOWN: f32 = 0.314;
        const NARROWEST: f32 = 3.5;
        const COVERS: f32 = 6.8;
        const TALLER: f32 = 1.8;
        let (camera, own) = (&floats[86..93], &floats[25..28]);
        let lens = camera[0][1].abs();
        if camera[3] != [0.0, 0.0, -1.0, 0.0] || lens < 0.5 || (own[1][3], own[2][3]) == (0.0, 0.0) {
            return None;
        }
        let eye: [f32; 3] = std::array::from_fn(|j| -(4..7).map(|k| camera[k][j] * camera[k][3]).sum::<f32>());
        let away: [f32; 3] = std::array::from_fn(|k| own[k][3] - eye[k]);
        // (the camera looks down its own third row, the other way)
        let ahead = -(0..3).map(|k| away[k] * camera[6][k]).sum::<f32>();
        let far = away.iter().map(|v| v * v).sum::<f32>().sqrt();
        if far < 1150.0 {
            return None;
        }
        let down = ((camera[6][1] * eye[1] + camera[6][2] * eye[2]) / eye[1].hypot(eye[2]).max(1.0)).clamp(-1.0, 1.0).asin();
        if (self.round > 0.0 || self.much > 0.0) && down - (1.0 / lens).atan() > DOWN {
            let size = |j: usize| (0..3).map(|k| own[k][j] * own[k][j]).sum::<f32>().sqrt() * (COVERS / lens).max(1.0) * 3.0;
            let (x, y, z, far) = (size(0), size(1), size(2), far.min(1700.0));
            return Some(std::array::from_fn(|k| [camera[4][k] * x, camera[5][k] * y, camera[6][k] * z, eye[k] - camera[6][k] * far]));
        }
        if lens >= NARROWEST || ahead < 1000.0 {
            return None;
        }
        // it turns w/ the title's camera, and is as far up as it is: seen from the exact one it's a bit up or down
        let lean = self.exact(camera).map_or(0.0, |look| down - look[4] as f32);
        let times = COVERS / lens;
        Some(std::array::from_fn(|k| {
            let middle = eye[k] - camera[6][k] * ahead;
            // (a bit up is a bit along what's up for the camera)
            [own[k][0] * times, own[k][1] * times * TALLER, own[k][2] * times, middle + (own[k][3] - middle) * times + camera[5][k] * ahead * lean]
        }))
    }

    /// the camera of that picture as it was asked for. The title has where things are around the cylinder in 65536 steps, so when
    /// what's looked at is 1 away the way there is off by up to three degrees, another time each picture. Each frame's lens
    /// begins a little further away than the last one's, that's what tells them apart: that, then left to right, along the
    /// ground, about and down
    fn exact(&self, camera: &[[f32; 4]]) -> Option<[f64; 5]> {
        let near = camera[2][3] / camera[2][2];
        self.looks.iter().find(|look| self.much == 1.0 && (look[0] - near).abs() < 0.004).map(|look| look.map(f64::from))
    }

    fn work(&self, camera: &[[f32; 4]]) -> Option<[u32; 32]> {
        // something seen from a point, not a flat picture
        if camera[3] != [0.0, 0.0, -1.0, 0.0] {
            return None;
        }
        let town = if self.round > 0.0 { f64::from(self.round) } else { TOWN };
        let row = |n: usize| camera[n].map(f64::from);
        let view = [row(4), row(5), row(6), [0.0, 0.0, 0.0, 1.0]];
        let seen = |view: [[f64; 4]; 4]| -> [[f64; 4]; 4] { std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| row(i)[k] * view[k][j]).sum())) };
        let back = inverse(seen(view))?;
        // the eye, where it looks, and the spot of ground there
        let eye: [f64; 3] = std::array::from_fn(|j| -(0..3).map(|k| view[k][j] * view[k][3]).sum::<f64>());
        let ahead = [-view[2][0], -view[2][1], -view[2][2]];
        let at = |far: f64| (eye[1] + ahead[1] * far, eye[2] + ahead[2] * far);
        // how far that is along the ground: the title counts there, and what it looks at is as far as it has told
        let along = |far: f64| {
            let (y, z) = at(far);
            let (rises, turned) = (y.hypot(z) - eye[1].hypot(eye[2]), (y * eye[2] - z * eye[1]).atan2(y * eye[1] + z * eye[2]) * town);
            ((ahead[0] * far).powi(2) + rises * rises + turned * turned).sqrt()
        };
        let away = f64::from(self.away);
        let (mut near, mut far) = (away * 0.5, away * 2.0);
        for _ in 0..40 {
            let middle = (near + far) / 2.0;
            if along(middle) < away { near = middle } else { far = middle }
        }
        // (the beach is 80 further down than the town)
        let good = |far: &f64| { let (y, z) = at(*far); (-56.0..90.0).contains(&(y.hypot(z) - town)) };
        let target = Some(near).filter(good).or_else(|| {
            let (a, b) = (ahead[1] * ahead[1] + ahead[2] * ahead[2], eye[1] * ahead[1] + eye[2] * ahead[2]);
            let c = eye[1] * eye[1] + eye[2] * eye[2] - (town + 14.0) * (town + 14.0);
            let under = b * b - a * c;
            (a > 1e-9 && under >= 0.0).then(|| (-b - under.sqrt()) / a).filter(|far| (0.0..900.0).contains(far))
        })?;
        let (y, z) = at(target);
        let long = y.hypot(z);
        let (up, less) = ([y / long, z / long], (1.0 - f64::from(self.much)) / town);
        // the title has put its camera on the round town too, so that comes along: the eye is laid out like all the rest, looks
        // at the same spot, and what's up is up from the ground there. Left where it was it leans, the most on a diagonal
        let eye_flat = unrolled([eye[1], eye[2]], up, less, town);
        let much = f64::from(self.much);
        let eyes = [eye[0], eye_flat[0], eye_flat[1]];
        let to = [eye[0] + ahead[0] * target, y, z];
        let unit = |v: [f64; 3]| { let long = v.iter().map(|c| c * c).sum::<f64>().sqrt(); v.map(|c| c / long) };
        let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let behind = unit(std::array::from_fn(|j| eyes[j] - to[j]));
        let above = [0.0, up[0], up[1]];
        let above = std::array::from_fn(|j| view[1][j] + (above[j] - view[1][j]) * much);
        let side = unit(cross(above, behind));
        let turned = [side, cross(behind, side), behind];
        let placed = std::array::from_fn(|i| match turned.get(i) {
            Some(row) => [row[0], row[1], row[2], -(0..3).map(|k| row[k] * eyes[k]).sum::<f64>()],
            None => [0.0, 0.0, 0.0, 1.0],
        });
        let (placed, up) = match self.exact(camera) {
            Some([_, x, along, about, down]) => {
                let up = [(along / town).cos(), (along / town).sin()];
                let on = [-up[1], up[0]];
                let high = eye[1].hypot(eye[2]);
                // across, up and along are the axes there
                let rows = [[about.cos(), 0.0, -about.sin()], [-down.sin() * about.sin(), down.cos(), -down.sin() * about.cos()], [down.cos() * about.sin(), down.sin(), down.cos() * about.cos()]];
                let placed = std::array::from_fn(|i| match rows.get(i) {
                    Some([a, b, c]) => [*a, b * up[0] + c * on[0], b * up[1] + c * on[1], -(a * x + b * high)],
                    None => [0.0, 0.0, 0.0, 1.0],
                });
                (placed, up)
            }
            None => (placed, up),
        };
        let whole = seen(placed);
        let mut words = [0u32; 32];
        let rest = [up[0], up[1], less, town];
        for (to, from) in words.iter_mut().zip([back[0], back[1], back[2], whole[0], whole[1], whole[2], whole[3], rest].as_flattened()) {
            *to = (*from as f32).to_bits();
        }
        Some(words)
    }
}

/// what the shader's does to a point, across the town's axis
fn unrolled(at: [f64; 2], up: [f64; 2], less: f64, town: f64) -> [f64; 2] {
    let on = [-up[1], up[0]];
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let along = dot(at, on).atan2(dot(at, up)) * town;
    let high = at[0].hypot(at[1]) - town;
    let turn = along * less;
    let part = |v: f64| if v.abs() < 1e-6 { 1.0 } else { v.sin() / v };
    let (a, b) = (part(turn), part(turn / 2.0));
    let (rises, goes) = (town + high * turn.cos() - along * turn / 2.0 * b * b, along * a + high * turn.sin());
    [up[0] * rises + on[0] * goes, up[1] * rises + on[1] * goes]
}

fn inverse(from: [[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut rows: [[f64; 8]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| if j < 4 { from[i][j] } else { f64::from(u8::from(j - 4 == i)) }));
    for column in 0..4 {
        let best = (column..4).max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs()))?;
        rows.swap(column, best);
        let lead = rows[column][column];
        if lead.abs() < 1e-12 {
            return None;
        }
        rows[column] = rows[column].map(|value| value / lead);
        for other in (0..4).filter(|&other| other != column) {
            let times = rows[other][column];
            let from = rows[column];
            for (value, less) in rows[other].iter_mut().zip(from) {
                *value -= less * times;
            }
        }
    }
    Some(std::array::from_fn(|i| std::array::from_fn(|j| rows[i][j + 4])))
}

/// the translator's Vulkan flavoured source as this context takes it
fn vertex_source(translated: &str) -> String {
    let text = source(translated, None)
        .replace("#version 430 core\n", "#version 430 core\nout gl_PerVertex { vec4 gl_Position; };\n")
        .replace("gl_VertexIndex", "gl_VertexID")
        // an upside down buffer: GL has no viewport of negative height
        .replace("gl_Position = vec4(position.xy, -position.z, position.w);", "gl_Position = vec4(position.x, pad[0] != 0u ? -position.y : position.y, -position.z, position.w);");
    debug_assert!(text.contains("pad[0] != 0u"));
    slim(text)
}

const STAGE_REGISTERS: [usize; 6] = [0x0C0, 0x0C8, 0x0D0, 0x0D8, 0x0F0, 0x0F8];
const REG_UPDATE_BUFFER: usize = 0x0E0;
const REG_BUFFER_COLOR: usize = 0x0FD;
const REG_BLEND_COLOR: usize = 0x103;
/// the registers raster.frag has constants for, then what the port writes out itself: [29] fog and the texture units'
/// edges, [30] and [31] the lighting's own switches, [32] and [33] its lookups, [34] and [35] each light's
const FRAGMENT_CONSTANTS: usize = 36;
/// ahead of the setups in their file: another count or meaning of the words above needs another one of these
const SETUPS_MAGIC: &[u8; 8] = b"ACNLFS2\n";
const PROCTEX_WORDS: usize = 8;
const FOG_WORDS: usize = 4;
const UNIFORM_WORDS: usize = 12 * 4 + 4 + 3 * 4 + 4 + 328 + PROCTEX_WORDS + FOG_WORDS;
const TABLES_FLOATS: usize = (24 * 256 + 3 * proctex::MAP_ENTRIES + 4 * proctex::COLOR_ENTRIES + fog::ENTRIES) * 2;
const MOST_TEXTURES: usize = 1024;

/// in the words of shading_words: the switch and what the switched on part reads
const FLAT_SWITCH: usize = 96 * 4 + 4 * 4 + 3;
const ATTRIBUTES_AT: usize = 96 * 4 + 4 * 4 + 4 + 24 + 4 + 4;

const VERTEX: &str = include_str!("../../shaders/raster.vert");
const FRAGMENT: &str = include_str!("../../shaders/raster.frag");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Color(ColorFormat),
    /// bytes a sample: 2 for D16, 3 for D24, 4 for D24S8
    Depth(u32),
}

impl Kind {
    /// what the texture for one is made of
    fn stored(self) -> u32 {
        match self {
            Kind::Color(_) => glow::RGBA8,
            Kind::Depth(2) => glow::DEPTH_COMPONENT16,
            Kind::Depth(_) => glow::DEPTH24_STENCIL8,
        }
    }

    fn bytes(self) -> u32 {
        match self {
            Kind::Color(format) => format.bytes_per_pixel() as u32,
            Kind::Depth(bytes) => bytes,
        }
    }
}

/// draws a screen upright from its buffer, which holds it column by column, bottom to top
pub(crate) const UPRIGHT_VERTEX: &str = "#version 430 core
out vec2 uv;
void main() {
    uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}";
const UPRIGHT_FRAGMENT: &str = "#version 430 core
in vec2 uv;
layout(location = 0) uniform vec2 rows;
layout(location = 1) uniform float across;
layout(location = 2) uniform vec2 inside;
layout(binding = 0) uniform sampler2D buffer_texture;
out vec4 color;
void main() { color = vec4(texture(buffer_texture, min(vec2(uv.y * across, rows.x + uv.x * rows.y), inside)).rgb, 1.0); }";
/// the same for the big picture: a Catmull-Rom filter in nine looks, whose edges stay sharp where a bilinear one's blur,
/// kept between the four texels about the place so nothing gets a halo
const CRISP_FRAGMENT: &str = "#version 430 core
in vec2 uv;
layout(location = 0) uniform vec2 rows;
layout(location = 1) uniform float across;
layout(location = 2) uniform vec2 inside;
layout(binding = 0) uniform sampler2D buffer_texture;
out vec4 color;
vec3 look(vec2 at, vec2 size) { return texture(buffer_texture, min(at / size, inside)).rgb; }
void main() {
    vec2 size = vec2(textureSize(buffer_texture, 0));
    vec2 at = vec2(uv.y * across, rows.x + uv.x * rows.y) * size;
    vec2 near = floor(at - 0.5) + 0.5;
    vec2 f = at - near;
    vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    vec2 w3 = f * f * (-0.5 + 0.5 * f);
    vec2 w12 = w1 + w2;
    vec2 a = near - 1.0, b = near + w2 / w12, c = near + 2.0;
    vec3 sum = (look(vec2(a.x, a.y), size) * w0.x + look(vec2(b.x, a.y), size) * w12.x + look(vec2(c.x, a.y), size) * w3.x) * w0.y
        + (look(vec2(a.x, b.y), size) * w0.x + look(vec2(b.x, b.y), size) * w12.x + look(vec2(c.x, b.y), size) * w3.x) * w12.y
        + (look(vec2(a.x, c.y), size) * w0.x + look(vec2(b.x, c.y), size) * w12.x + look(vec2(c.x, c.y), size) * w3.x) * w3.y;
    ivec2 corner = ivec2(near), last = ivec2(inside * size);
    vec3 p = texelFetch(buffer_texture, min(corner, last), 0).rgb, q = texelFetch(buffer_texture, min(corner + ivec2(1, 0), last), 0).rgb;
    vec3 r = texelFetch(buffer_texture, min(corner + ivec2(0, 1), last), 0).rgb, s = texelFetch(buffer_texture, min(corner + ivec2(1, 1), last), 0).rgb;
    color = vec4(clamp(sum, min(min(p, q), min(r, s)), max(max(p, q), max(r, s))), 1.0);
}";

/// a flat picture (a letter, an icon) made again a few times its size, w/ the edges drawn sharp: a smooth filter says where
/// between the light and the dark side of an edge a point lies, and past a narrow band it's all the one or the other.
/// Soft shades, where the texels about it hardly differ, only get the smooth filter
pub(crate) const HONE_FRAGMENT: &str = "#version 430 core
in vec2 uv;
layout(location = 0) uniform ivec4 how;
layout(binding = 0) uniform sampler2D small;
out vec4 color;
vec4 texel(ivec2 at) {
    ivec2 size = textureSize(small, 0);
    ivec2 around = ivec2(how.x == 1 ? (at.x + size.x) % size.x : clamp(at.x, 0, size.x - 1), how.y == 1 ? (at.y + size.y) % size.y : clamp(at.y, 0, size.y - 1));
    return texelFetch(small, around, 0);
}
vec4 weights(float f) {
    return vec4(f * (-0.5 + f * (1.0 - 0.5 * f)), 1.0 + f * f * (-2.5 + 1.5 * f), f * (0.5 + f * (2.0 - 1.5 * f)), f * f * (-0.5 + 0.5 * f));
}
void main() {
    vec2 at = uv * vec2(textureSize(small, 0)) - 0.5;
    ivec2 corner = ivec2(floor(at));
    vec4 x = weights(at.x - floor(at.x)), y = weights(at.y - floor(at.y));
    vec4 sum = vec4(0.0), low = vec4(1.0), high = vec4(0.0);
    for (int j = 0; j < 4; j++) for (int i = 0; i < 4; i++) {
        vec4 t = texel(corner + ivec2(i - 1, j - 1));
        sum += t * x[i] * y[j];
        low = min(low, t);
        high = max(high, t);
    }
    vec4 range = high - low;
    vec4 steep = mix(vec4(1.0), vec4(float(how.z) * 0.6), smoothstep(vec4(0.25), vec4(0.6), range));
    vec4 way = clamp(((sum - low) / max(range, vec4(1e-4)) - 0.5) * steep + 0.5, 0.0, 1.0);
    color = low + range * way;
}";
/// how much memory pictures made again may take
const MOST_HONED: u32 = 96 << 20;

/// how many times the console's resolution the top screen is drawn in each way, and the most it can go to
pub(crate) static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
pub(crate) const MOST_SCALE: u32 = 4;
/// how large the plate w/ the date and the time is drawn next to its own size (an f32's bits)
pub(crate) static CLOCK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3F80_0000);
/// the plate's picture, and how many draws at most come right after it for what's written on it
const PLATE: u64 = 0xdf04_5ed2_6ce0_ae3b;
const PLATE_DRAWS: u32 = 16;

/// a guest buffer the GPU holds
/// a tiled one has row 0 of the texture at window row 0, the buffer's last row in memory,
/// a linear one (a display transfer's output) has them in memory's order
struct Surface {
    addr: u32,
    width: u32,
    height: u32,
    kind: Kind,
    linear: bool,
    texture: glow::Texture,
    /// how many times its size the texture has room for, and what it's drawn at now, from the texture's first corner on
    room: u32,
    scale: u32,
    /// holds what memory did, not a picture drawn here
    loaded: bool,
    /// drawn into since memory last had it
    dirty: bool,
    /// the texture holds what memory does, or newer
    valid: bool,
    /// moves whenever the texture changes
    version: u64,
}

/// a texture copied from the buffer it was drawn into
struct Copied {
    texture: glow::Texture,
    scale: u32,
    source: usize,
    version: u64,
    used: u64,
}

impl Surface {
    fn len(&self) -> u32 {
        self.width * self.height * self.kind.bytes()
    }

    /// where a texel of the texture lies in the buffer
    fn offset(&self, x: u32, y: u32) -> usize {
        let bpp = self.kind.bytes();
        match self.linear {
            true => ((y * self.width + x) * bpp) as usize,
            false => morton_offset(x, self.height - 1 - y, self.width, bpp) as usize,
        }
    }

    /// the row of the buffer (in memory's order) an addr starts, when `rows` whole ones follow it
    fn row_at(&self, addr: u32, rows: u32) -> Option<u32> {
        let row = self.width * self.kind.bytes();
        // a tiled buffer only splits between rows of tiles
        let step = if self.linear { row } else { row * 8 };
        let offset = addr.checked_sub(self.addr)?;
        (offset % step == 0 && offset / row + rows <= self.height).then_some(offset / row)
    }

    fn overlaps(&self, addr: u32, len: u32) -> bool {
        u64::from(addr) < u64::from(self.addr) + u64::from(self.len()) && u64::from(self.addr) < u64::from(addr) + u64::from(len)
    }
}

/// where the time went since the last report
/// one buffer, always mapped, that what each draw needs is written along, instead of a new buffer apiece: a part is
/// written again only once the GPU is thru the draws that read it
struct Ring {
    buffer: glow::Buffer,
    map: *mut u8,
    at: usize,
    fences: [Option<glow::Fence>; PARTS],
    /// counts the parts begun, what was written in this one is safe till the next
    turn: u64,
    /// for the GPU to be thru w/ the next part
    waited: Duration,
}

const PARTS: usize = 4;
const PART: usize = 8 << 20;
/// what a buffer range has to start on, at most
const ALIGN: usize = 256;

fn aligned(length: usize) -> usize {
    (length.max(1) + ALIGN - 1) / ALIGN * ALIGN
}

impl Ring {
    unsafe fn new(gl: &glow::Context) -> Result<Ring, String> {
        // GL_MAP_WRITE_BIT, GL_MAP_PERSISTENT_BIT and GL_MAP_COHERENT_BIT
        let access = 0x2 | 0x40 | 0x80;
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(glow::COPY_WRITE_BUFFER, Some(buffer));
        gl.buffer_storage(glow::COPY_WRITE_BUFFER, (PARTS * PART) as i32, None, access);
        let map = gl.map_buffer_range(glow::COPY_WRITE_BUFFER, 0, (PARTS * PART) as i32, access);
        if map.is_null() {
            return Err("the draws' buffer can't be mapped".to_owned());
        }
        Ok(Ring { buffer, map, at: 0, fences: [None; PARTS], turn: 1, waited: Duration::ZERO })
    }

    /// makes room for a draw's pieces, that long together w/ each aligned, in one part, false when a part doesn't hold them
    unsafe fn reserve(&mut self, gl: &glow::Context, length: usize) -> bool {
        if length >= PART {
            return false;
        }
        let part = self.at / PART;
        // a part is never filled to the end, or at would sit on the next one's start w/o having waited for it
        let inside = self.at - part * PART;
        if part >= PARTS || inside + length >= PART {
            let done = (self.at.saturating_sub(1)) / PART;
            if let Some(old) = self.fences[done].take() {
                gl.delete_sync(old);
            }
            let began = Instant::now();
            self.fences[done] = gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0).ok();
            let next = (done + 1) % PARTS;
            if let Some(fence) = self.fences[next].take() {
                // GL_TIMEOUT_EXPIRED: not thru them yet
                while gl.client_wait_sync(fence, glow::SYNC_FLUSH_COMMANDS_BIT, 1_000_000_000) == 0x911B {}
                gl.delete_sync(fence);
            }
            self.waited += began.elapsed();
            self.at = next * PART;
            self.turn += 1;
        }
        true
    }

    /// writes a piece the room was made for, giving where it lies and how long it is
    unsafe fn push(&mut self, piece: &[u8]) -> (i32, i32) {
        let at = self.at;
        std::ptr::copy_nonoverlapping(piece.as_ptr(), self.map.add(at), piece.len());
        self.at += aligned(piece.len());
        (at as i32, piece.len().max(4) as i32)
    }
}

/// how many pairs of pictures in a row it takes to believe in them
const PAIRS: u32 = 8;

/// the title draws the top screen once for each eye, the slider all the way down or not: the same buffer drawn and copied
/// out twice, then the bottom screen. Nobody sees the second one here, so it isn't drawn
#[derive(Default)]
struct Eyes {
    /// the buffer whose first picture was just copied out, the second one's draws go into it next
    second: Option<u32>,
    pairs: u32,
    /// the buffer the bottom screen's picture goes into next. That one stays at the console's size: what's on it is told
    /// by its very pixels
    bottom: Option<u32>,
    /// where pictures that went on a screen lay, never the second eye's
    shown: std::collections::VecDeque<u32>,
}

impl Eyes {
    /// are draws into that buffer the second eye's
    fn unseen(&self, target: u32) -> bool {
        self.pairs >= PAIRS && self.second == Some(target)
    }

    fn show(&mut self, addr: u32) {
        if !self.shown.contains(&addr) {
            self.shown.push_back(addr);
            if self.shown.len() > 12 {
                self.shown.pop_front();
            }
        }
    }

    /// a picture that tall is copied out of a buffer, false when there's nothing to copy since it wasn't drawn
    fn copy(&mut self, source: u32, output: u32, tall: bool) -> bool {
        let drawn = !self.unseen(source);
        let second = self.second.take() == Some(source);
        self.bottom = None;
        if second && tall && !self.shown.contains(&output) {
            self.pairs = (self.pairs + 1).min(PAIRS);
            self.bottom = Some(source);
        } else {
            if second {
                self.pairs = 0;
            }
            if tall {
                self.second = Some(source);
            }
        }
        drawn
    }
}

const MOST_TABLES: usize = 128;

/// two hashes run side by side, a wrong match would light things wrong
fn marked([a, b]: [u64; 2], [x, y]: [u64; 2]) -> [u64; 2] {
    [(a ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29), (b.rotate_left(23) ^ y).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)]
}

fn table_mark(table: &[[f32; 2]; 256]) -> [u64; 2] {
    table.iter().fold([0x51, 0xA7], |mark, [value, step]| {
        let word = (value.to_bits() as u64) << 32 | step.to_bits() as u64;
        marked(mark, [word; 2])
    })
}

/// how to tell that the GPU is thru w/ a copy
enum Wait {
    Fence(glow::Fence),
    /// it writes this number behind the pixels after them, looking there takes nothing from the driver
    Number(u32),
}

/// a screen on its way from the GPU
struct Glimpse {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    /// writes the texture into the buffer, rows from the top, drawing into a picture nobody looks at
    /// and where the buffer is mapped: asking the driver for its bytes waits for whatever the GPU is at
    /// none when the driver won't have it, then the pixels are read, rows from the bottom
    take: Option<(glow::Program, *const u16)>,
    sink: glow::Framebuffer,
    buffer: glow::Buffer,
    /// set while the copy is under way
    wait: Option<Wait>,
    /// where the program takes the number it leaves at the end, and the last one
    number: (Option<glow::UniformLocation>, u32),
}

/// for frag_test.txt: every draw, buffer and size as ever w/ next to no work for each pixel
const PROBE_PLAIN: &str = "#version 430 core
layout(location = 0) in vec4 in_color;
layout(location = 0) out vec4 out_color;
void main() { out_color = clamp(in_color, 0.0, 1.0); }";
const PROBE_TEXTURE: &str = "#version 430 core
layout(location = 1) in vec4 in_texcoords01;
layout(location = 0) out vec4 out_color;
layout(binding = 0) uniform sampler2D texture0;
void main() { out_color = texture(texture0, vec2(in_texcoords01.x, 1.0 - in_texcoords01.y)); }";

/// what the clocks are on: the picture of both screens, and putting the top one in the window
const SCENE: usize = 0;
const WINDOW: usize = 1;
const TURNS: usize = 4;

/// queries whose time is wanted, which of them were ended since the last picture went up, and what they said plus one.
/// On the Switch the driver's own thread reads them (app/cores.c): asked from here the game would wait for all it had
/// handed over
#[unsafe(no_mangle)]
pub static nx_gpu_asked: [std::sync::atomic::AtomicU32; 2 * TURNS] = [const { std::sync::atomic::AtomicU32::new(0) }; 2 * TURNS];
#[unsafe(no_mangle)]
pub static nx_gpu_fresh: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[unsafe(no_mangle)]
pub static nx_gpu_told: [std::sync::atomic::AtomicU32; 2 * TURNS] = [const { std::sync::atomic::AtomicU32::new(0) }; 2 * TURNS];

/// how long the GPU takes, each picture: four queries going round, read when they're two pictures old and never waited for
struct Clocks {
    queries: [[Option<glow::Query>; TURNS]; 2],
    /// how many were begun, which one's under way
    turn: [usize; 2],
    running: Option<usize>,
    /// ended and not read yet
    waiting: [[bool; TURNS]; 2],
    /// ns, how many, the longest
    sum: [(u64, u32, u32); 2],
    /// the scene's longest since it was last asked
    lately: u32,
    skipped: u32,
}

impl Clocks {
    fn new(gl: &glow::Context) -> Clocks {
        // SAFETY: plain object creation
        let queries = std::array::from_fn(|_| std::array::from_fn(|_| unsafe { gl.create_query() }.ok()));
        Clocks { queries, turn: [0; 2], running: None, waiting: [[false; TURNS]; 2], sum: [(0, 0, 0); 2], lately: 0, skipped: 0 }
    }

    /// true when it began: one is enough at a time, and one whose answer isn't in yet is left alone
    fn begin(&mut self, gl: &glow::Context, what: usize) -> bool {
        if self.running.is_some() {
            return false;
        }
        self.collect(gl, what);
        let slot = self.turn[what] % TURNS;
        let Some(query) = self.queries[what][slot] else { return false };
        if self.waiting[what][slot] {
            self.skipped += 1;
            // the ring stands till that one's read
            return false;
        }
        // SAFETY: no other of its kind is under way
        unsafe { gl.begin_query(glow::TIME_ELAPSED, query) };
        self.running = Some(what);
        true
    }

    fn end(&mut self, gl: &glow::Context, what: usize) {
        if self.running != Some(what) {
            return;
        }
        // SAFETY: begun above
        unsafe { gl.end_query(glow::TIME_ELAPSED) };
        let slot = self.turn[what] % TURNS;
        self.waiting[what][slot] = true;
        if let Some(query) = self.queries[what][slot] {
            use std::sync::atomic::Ordering::{Relaxed, Release};
            nx_gpu_asked[what * TURNS + slot].store(query.0.get(), Relaxed);
            nx_gpu_fresh.fetch_or(1 << (what * TURNS + slot), Release);
        }
        self.turn[what] += 1;
        self.running = None;
    }

    fn collect(&mut self, gl: &glow::Context, what: usize) {
        use std::sync::atomic::Ordering::Acquire;
        for slot in 0..TURNS {
            if !self.waiting[what][slot] {
                continue;
            }
            // two or more pictures old
            let old = (self.turn[what] + TURNS - 1 - slot) % TURNS >= 1;
            let Some(query) = self.queries[what][slot].filter(|_| old) else { continue };
            let at = what * TURNS + slot;
            if cfg!(target_os = "horizon") {
                let told = nx_gpu_told[at].swap(0, Acquire);
                if told == 0 {
                    continue;
                }
                self.add(what, told - 1);
            } else {
                // SAFETY: the query ended
                unsafe {
                    if gl.get_query_parameter_u32(query, glow::QUERY_RESULT_AVAILABLE) == 0 {
                        continue;
                    }
                    self.add(what, gl.get_query_parameter_u32(query, glow::QUERY_RESULT));
                }
            }
            self.waiting[what][slot] = false;
        }
    }

    fn add(&mut self, what: usize, ns: u32) {
        // over a second is no picture's, a query that was cut in two
        if ns > 1_000_000_000 {
            return;
        }
        if what == SCENE {
            self.lately = self.lately.max(ns);
        }
        let (sum, count, most) = &mut self.sum[what];
        (*sum, *count, *most) = (*sum + u64::from(ns), *count + 1, (*most).max(ns));
    }

    /// ms on average for each, and the scene's longest
    fn take(&mut self, gl: &glow::Context) -> ([f64; 2], f64) {
        self.collect(gl, SCENE);
        self.collect(gl, WINDOW);
        let most = f64::from(self.sum[SCENE].2) / 1e6;
        (self.sum.map(|(sum, count, _)| sum as f64 / f64::from(count.max(1)) / 1e6), most)
    }

    fn said(&mut self) -> String {
        let read = std::mem::take(&mut self.sum)[SCENE].1;
        format!("{read} medidas e {} puladas", std::mem::take(&mut self.skipped))
    }
}

/// what the draws since the last report were like
#[derive(Default)]
struct Counts {
    draws: u32,
    lit: u32,
    tested: u32,
    deep: u32,
    pictures: u32,
    /// framebuffers drawn into at more than their own size, this picture's and all
    now: Vec<(u32, u32)>,
    enlarged: u32,
}

impl Counts {
    fn of(&mut self, c: &[u32; FRAGMENT_CONSTANTS]) {
        self.draws += 1;
        self.lit += c[26];
        self.tested += (c[27] != 0) as u32;
        self.deep += (c[28] & 4 != 0) as u32;
    }

    fn enlarged(&mut self, color: u32, depth: u32) {
        if !self.now.contains(&(color, depth)) {
            self.now.push((color, depth));
        }
    }

    fn picture(&mut self) {
        self.pictures += 1;
        self.enlarged += self.now.len() as u32;
        self.now.clear();
    }

    fn take(&mut self) -> String {
        let c = Counts { now: std::mem::take(&mut self.now), ..std::mem::take(self) };
        self.now = c.now;
        let part = |n: u32| n * 100 / c.draws.max(1);
        format!("FBOs ampliados por imagem {:.1} | desenhos com luz {}%, com teste de alfa {}%, com profundidade no shader {}%", f64::from(c.enlarged) / f64::from(c.pictures.max(1)), part(c.lit), part(c.tested), part(c.deep))
    }
}

#[derive(Default)]
struct Times {
    links: u32,
    link: Duration,
    reads: u32,
    read: Duration,
    tile: Duration,
    loads: u32,
    load: Duration,
    clears: u32,
    copies: u32,
    transfers: u32,
    textures: u32,
    texture: Duration,
    /// draws for the eye nobody has here
    unseen: u32,
    /// flat pictures made again bigger
    honed: u32,
    /// sets of lookup tables not seen b4
    tables: u32,
    draw: Duration,
    /// of the draws, handing the data over and the draw command itself
    data: Duration,
    call: Duration,
}

pub(crate) struct Gl {
    times: Times,
    /// the combiner setups seen, one after the other, so the next run compiles them b4 it starts
    cache: Option<std::path::PathBuf>,
    /// the mark of a run that hasn't got past its first frames, and how many screens it has shown
    busy: Option<(std::path::PathBuf, u32)>,
    /// setups whose programs are kept but not w/ the driver yet: one goes w/ each screen shown, or when it's drawn w/
    pending: Vec<[u32; FRAGMENT_CONSTANTS]>,
    /// a vertex and a fragment program together
    pairs: HashMap<(u32, u32), u32>,
    /// something other than a draw used a program since the last one
    strayed: bool,
    /// told to shade every pixel w/ next to nothing, to see what shading costs: w/o and w/ a texture
    probe: Option<[glow::Program; 2]>,
    /// glPolygonOffset's units for a whole depth range, D24 and D16, none where it can't be told
    offsets: [Option<f32>; 2],
    counts: Counts,
    clocks: Clocks,
    /// fragment programs made here, not loaded
    compiled: u32,
    eyes: Eyes,
    /// SCALE as of this picture
    scale: u32,
    /// what it said last, in ms, 0 when it had nothing
    pub(crate) took: [f64; 3],
    trace: bool,
    glimpse: Option<Glimpse>,
    copies: HashMap<super::DrawnTexture, Copied>,
    /// each buffer's texture alone in a framebuffer
    alone: HashMap<glow::Texture, glow::Framebuffer>,
    gl: glow::Context,
    /// glow has no glLogicOp
    set_logic_op: unsafe extern "system" fn(u32),
    pipelines: Pipelines,
    placed_vertex: glow::Program,
    vertex_programs: HashMap<VertexKey, Option<glow::Program>>,
    /// the vertex shaders' block and inputs
    shading: glow::Buffer,
    shader_inputs: glow::Buffer,
    /// none when told to keep a buffer apiece, or it can't be had
    ring: Option<Ring>,
    shades: bool,
    /// draws shaded on the GPU and on the CPU
    drawn: [u32; 2],
    /// vertex arrays by how they read their attributes
    formats: HashMap<Format, glow::VertexArray>,
    /// told to decode every draw's vertices on the CPU
    decodes: bool,
    last_block: Block,
    last_shading: Block,
    /// kept from draw to draw for their room
    floats: Vec<f32>,
    flat: Flat,
    shading_data: Vec<u32>,
    uniform_words: Vec<u32>,
    moved: Vec<u8>,
    surfaces: Vec<Surface>,
    framebuffers: HashMap<(glow::Texture, Option<glow::Texture>), glow::Framebuffer>,
    programs: HashMap<[u32; FRAGMENT_CONSTANTS], Option<glow::Program>>,
    /// by where the texels lie, w/ the draw that last used each and the bytes one made again takes
    textures: HashMap<usize, (glow::Texture, Arc<[[u8; 4]]>, u64, u32)>,
    /// the program that makes flat pictures again bigger, and where it takes how
    hone: Option<(glow::Program, Option<glow::UniformLocation>)>,
    honed_bytes: u32,
    /// the last picture that could be the date's plate, and if it is; how many more draws may be the plate's
    plate: Option<(Arc<[[u8; 4]]>, bool)>,
    plate_left: u32,
    samplers: HashMap<[i32; 8], glow::Sampler>,
    blank: glow::Texture,
    vertex_array: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    uniforms: glow::Buffer,
    /// the lookup tables' buffer as of the last draw, and what it was made from
    tables: glow::Buffer,
    tables_held: Option<(u64, u64, u64, u64)>,
    /// each lighting table's own mark, and the generation it was taken at
    tables_marks: Box<[(u64, u64, [u64; 2]); crate::lighting::TABLES]>,
    /// a buffer for each set of tables seen, and the draw that last had it: titles send the same few over and over, one
    /// for each material, and a buffer this big has the driver's thread and this one wait for each other
    tables_kept: HashMap<([u64; 2], u64, u64), (glow::Buffer, u64)>,
    draws: u64,
    /// for putting buffers on the screen: the program, an empty vertex array and the filtering
    upright: (glow::Program, glow::VertexArray, glow::Sampler),
    /// where "rows" and "across" are in the program that shows a screen, asked once: the driver answers only when it's
    /// thru all it was given
    placing: [[Option<glow::UniformLocation>; 3]; 2],
    /// the program for the big picture
    crisp: Option<glow::Program>,
}

/// a texture's pixels into a buffer, rows from the top
const TAKE_FRAGMENT: &str = "#version 430 core
layout(binding = 0) uniform sampler2D picture;
layout(std430, binding = 7) writeonly buffer Out { uint pixels[]; };
uniform uint wide;
uniform uint tall;
uniform uint number;
uint five(vec4 c) { uvec3 e = uvec3(c.rgb * 255.0 + 0.5); return e.r >> 3 << 11 | e.g >> 2 << 5 | e.b >> 3; }
out vec4 color;
void main() {
    uvec2 at = uvec2(gl_FragCoord.xy);
    if (number != 0u) {
        pixels[tall * wide / 2u] = number;
        color = vec4(0.0);
        return;
    }
    // two pixels a word, 565 like the console's screens are
    vec4 left = texelFetch(picture, ivec2(at.x * 2u, at.y), 0);
    vec4 right = texelFetch(picture, ivec2(at.x * 2u + 1u, at.y), 0);
    pixels[(tall - 1u - at.y) * wide / 2u + at.x] = five(left) | five(right) << 16;
    color = left;
}
";

unsafe fn upright(gl: &glow::Context) -> Result<(glow::Program, glow::VertexArray, glow::Sampler), String> {
    upright_with(gl, UPRIGHT_FRAGMENT)
}

unsafe fn upright_with(gl: &glow::Context, fragment: &str) -> Result<(glow::Program, glow::VertexArray, glow::Sampler), String> {
    let program = gl.create_program()?;
    for (kind, text) in [(glow::VERTEX_SHADER, UPRIGHT_VERTEX), (glow::FRAGMENT_SHADER, fragment)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, text);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader));
        }
        gl.attach_shader(program, shader);
        gl.delete_shader(shader);
    }
    gl.link_program(program);
    if !gl.get_program_link_status(program) {
        return Err(gl.get_program_info_log(program));
    }
    let sampler = gl.create_sampler()?;
    for (name, value) in [(glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
        gl.sampler_parameter_i32(sampler, name, value as i32);
    }
    Ok((program, gl.create_vertex_array()?, sampler))
}

/// takes out what lies from one mark up to another
fn cut(text: &mut String, from: &str, to: &str) {
    if let Some(start) = text.find(from) {
        if let Some(length) = text[start..].find(to) {
            text.replace_range(start..start + length, "");
        }
    }
}

/// the same w/ something else in its place
fn put(text: &mut String, from: &str, to: &str, new: &str) {
    if let Some(start) = text.find(from) {
        if let Some(length) = text[start..].find(to) {
            text.replace_range(start..start + length, new);
        }
    }
}

/// the words of a setup past the registers', out of the draw's block
fn setup_rest(c: &mut [u32; FRAGMENT_CONSTANTS], words: &[u32]) {
    let fog = words[48] & 7 == 5;
    c[29] = fog as u32 | ((fog && words[48] & 0x1_0000 != 0) as u32) << 1;
    let used = c[25];
    for unit in (0..3).filter(|unit| used >> unit & 1 != 0) {
        let config = words[52 + unit * 4];
        c[29] |= ((config >> 12 & 3 == 1) as u32 | ((config >> 8 & 3 == 1) as u32) << 1) << (4 + unit * 2);
    }
    c[29] |= ((c[25] & 1 != 0 && words[52] >> 28 & 7 == 3) as u32) << 2;
    if c[26] == 0 {
        return;
    }
    let l = &words[68..];
    let count = l[1].min(8);
    c[30] = l[0] & 15 | count << 4 | (l[4] & 1) << 8 | (l[5] & 1) << 9 | (l[6] & 1) << 10 | (l[7] & 3) << 11 | (l[2] & 0x1FF) << 16;
    c[31] = l[3] & 0xFFF;
    for i in (0..7).filter(|i| l[8 + i * 4] != 0) {
        c[32 + i / 4] |= (1 | (l[9 + i * 4] & 7) << 1 | ((l[10 + i * 4] != 0) as u32) << 4) << (i % 4 * 8);
    }
    for light in 0..count as usize {
        c[34 + light / 4] |= (l[40 + light * 36 + 32] & 0x7F) << (light % 4 * 8);
    }
}

/// what the texture units give, each as its registers have it
fn units(c: &[u32; FRAGMENT_CONSTANTS]) -> String {
    let mut out = String::new();
    for unit in (0..3).filter(|unit| c[25] >> unit & 1 != 0) {
        let uv = match unit {
            0 if c[29] & 4 != 0 => "in_texcoords01.xy / in_view.w",
            0 => "in_texcoords01.xy",
            2 if c[25] & (1 << 13) == 0 => "in_texcoord2",
            _ => "in_texcoords01.zw",
        };
        out.push_str(&format!("    vec2 uv{unit} = {uv};\n    precise vec2 st{unit} = vec2(uv{unit}.x, 1.0 - uv{unit}.y);\n    textures[{unit}] = texture(texture{unit}, st{unit});\n"));
        let edges = c[29] >> (4 + unit * 2) & 3;
        for (bit, axis) in [(1, "x"), (2, "y")] {
            if edges & bit != 0 {
                out.push_str(&format!("    if (st{unit}.{axis} < 0.0 || st{unit}.{axis} >= 1.0) textures[{unit}] = unpack_color(units[{unit}].y);\n"));
            }
        }
    }
    out
}

/// the lighting w/ only what this setup's lights and lookups do, term by term as the whole one has it
fn shade(c: &[u32; FRAGMENT_CONSTANTS]) -> String {
    let (config, count, bump, shadow) = (c[30] & 15, c[30] >> 4 & 15, c[30] >> 16, c[31]);
    let (fresnel_primary, fresnel_secondary, clamps, half, view) = (c[30] >> 8 & 1 != 0, c[30] >> 9 & 1 != 0, c[30] >> 10 & 1 != 0, c[30] >> 11 & 1 != 0, c[30] >> 12 & 1 != 0);
    let table = |i: usize| c[32 + i / 4] >> (i % 4 * 8) & 0x1F;
    let mut out = String::from("void shade(vec4 textures[4], out vec4 diffuse_out, out vec4 specular_out) {
    float length_q = length(in_quaternion);
    vec4 q = length_q > 0.0 ? in_quaternion / length_q : vec4(0.0, 0.0, 0.0, 1.0);
    vec4 shadow = vec4(1.0);
    vec3 surface_normal = vec3(0.0, 0.0, 1.0);
    vec3 surface_tangent = vec3(1.0, 0.0, 0.0);
");
    if shadow & 1 != 0 {
        out.push_str(&format!("    shadow = textures[{}];\n", shadow >> 4 & 3));
        if shadow & 0x100 != 0 {
            out.push_str("    shadow = vec4(1.0) - shadow;\n");
        }
    }
    match bump & 3 {
        1 => {
            out.push_str(&format!("    surface_normal = textures[{}].xyz * 2.0 - 1.0;\n", bump >> 4 & 3));
            if bump & 0x100 != 0 {
                out.push_str("    surface_normal.z = sqrt(max(1.0 - dot(surface_normal.xy, surface_normal.xy), 0.0));\n");
            }
        }
        2 => out.push_str(&format!("    surface_tangent = textures[{}].xyz * 2.0 - 1.0;\n", bump >> 4 & 3)),
        _ => {}
    }
    out.push_str("    vec3 normal = rotate(q, surface_normal);\n    vec3 view = in_view.xyz;\n");
    out.push_str(if config == 8 { "    vec3 tangent = rotate(q, surface_tangent);\n" } else { "" });
    out.push_str(if view { "    vec3 norm_view = normalize(view);\n" } else { "    vec3 norm_view = vec3(0.0);\n" });
    out.push_str("    precise vec4 diffuse_sum = vec4(0.0, 0.0, 0.0, 1.0);\n    precise vec4 specular_sum = vec4(0.0, 0.0, 0.0, 1.0);\n");
    for slot in 0..count as usize {
        let flags = c[34 + slot / 4] >> (slot % 4 * 8) & 0x7F;
        let light = format!("lights[{slot}]");
        out.push_str("    {\n");
        out.push_str(&if flags & 1 != 0 { format!("        vec3 light_vector = {light}.direction.xyz;\n") } else { format!("        vec3 light_vector = normalize({light}.position.xyz + view);\n") });
        out.push_str(if half { "        vec3 half_vector = norm_view + light_vector;\n        vec3 half_unit = normalize(half_vector);\n" } else { "        vec3 half_vector = vec3(0.0);\n        vec3 half_unit = vec3(0.0);\n" });
        out.push_str("        float distance = 1.0;\n");
        if flags & 16 != 0 {
            out.push_str(&format!("        vec3 offset = -view - {light}.position.xyz;
        float place = clamp({light}.distance.y * length(offset) + {light}.distance.x, 0.0, 1.0);
        float far = clamp(floor(place * 256.0), 0.0, 255.0);
        distance = lookup(DISTANCE + {light}.flags.y, uint(far), place * 256.0 - far);\n"));
        }
        for i in 0..7 {
            out.push_str(&format!("        float value{i} = 1.0;\n"));
            if table(i) & 1 == 0 || i == 6 && flags & 32 == 0 {
                continue;
            }
            let result = match table(i) >> 1 & 7 {
                0 => "dot(normal, half_unit)".to_owned(),
                1 => "dot(norm_view, half_unit)".to_owned(),
                2 => "dot(normal, norm_view)".to_owned(),
                3 => "dot(light_vector, normal)".to_owned(),
                4 => format!("dot(light_vector, {light}.spot.xyz)"),
                5 if config == 8 => "dot(half_unit - normal * dot(normal, half_unit), tangent)".to_owned(),
                _ => "0.0".to_owned(),
            };
            let from = ["DISTRIBUTION0", "DISTRIBUTION1", "FRESNEL", "REFLECT_RED", "REFLECT_GREEN", "REFLECT_BLUE"].get(i).map_or_else(|| format!("SPOTLIGHT + {light}.flags.y"), |name| (*name).to_owned());
            out.push_str(&format!("        {{\n            float result = {result};\n"));
            if table(i) & 16 != 0 {
                out.push_str(if flags & 2 != 0 { "            result = abs(result);\n" } else { "            result = max(result, 0.0);\n" });
                out.push_str("            float e = clamp(floor(result * 256.0), 0.0, 255.0);\n            uint entry = uint(e);\n            float delta = result * 256.0 - e;\n");
            } else {
                out.push_str("            float e = clamp(floor(result * 128.0), -128.0, 127.0);\n            uint entry = uint(int(e)) & 0xFFu;\n            float delta = result * 128.0 - e;\n");
            }
            out.push_str(&format!("            value{i} = uintBitsToFloat(lookups[{i}].w) * lookup({from}, entry, delta);\n        }}\n"));
        }
        let (green, blue) = (if table(4) & 1 != 0 { "value4" } else { "value3" }, if table(5) & 1 != 0 { "value5" } else { "value3" });
        out.push_str(&format!("        vec3 reflect_color = vec3(value3, {green}, {blue});
        vec3 specular0 = {light}.specular0.rgb * value0;
        vec3 specular1 = value1 * reflect_color * {light}.specular1.rgb;\n"));
        if slot as u32 + 1 == count && table(2) & 1 != 0 {
            out.push_str(if fresnel_primary { "        diffuse_sum.a = value2;\n" } else { "" });
            out.push_str(if fresnel_secondary { "        specular_sum.a = value2;\n" } else { "" });
        }
        out.push_str(&format!("        float facing = dot(light_vector, normal);\n        facing = {};\n", if flags & 2 != 0 { "abs(facing)" } else { "max(facing, 0.0)" }));
        out.push_str(if clamps { "        float highlights = facing == 0.0 ? 0.0 : 1.0;\n" } else { "        float highlights = 1.0;\n" });
        if flags & 12 != 0 {
            out.push_str("        float length2 = dot(half_vector, half_vector);\n        float factor = length2 == 0.0 ? 0.0 : min(facing / length2, 1.0);\n");
            out.push_str(if flags & 4 != 0 { "        specular0 *= factor;\n" } else { "" });
            out.push_str(if flags & 8 != 0 { "        specular1 *= factor;\n" } else { "" });
        }
        let shadowed = |bit: u32| if flags & 64 != 0 && shadow & 1 != 0 && shadow & bit != 0 { "shadow.rgb" } else { "vec3(1.0)" };
        out.push_str(&format!("        vec3 diffuse = ({light}.diffuse.rgb * facing + {light}.ambient.rgb) * distance * value6;
        vec3 specular = (specular0 + specular1) * highlights * distance * value6;
        diffuse_sum.rgb += diffuse * {};
        specular_sum.rgb += specular * {};\n    }}\n", shadowed(0x200), shadowed(0x400)));
    }
    if shadow & 0x800 != 0 {
        out.push_str(if fresnel_primary { "    diffuse_sum.a *= shadow.a;\n" } else { "" });
        out.push_str(if fresnel_secondary { "    specular_sum.a *= shadow.a;\n" } else { "" });
    }
    out.push_str("    diffuse_sum.rgb += global_ambient.rgb;
    diffuse_out = vec4(quantize(diffuse_sum.r), quantize(diffuse_sum.g), quantize(diffuse_sum.b), quantize(diffuse_sum.a));
    specular_out = vec4(quantize(specular_sum.r), quantize(specular_sum.g), quantize(specular_sum.b), quantize(specular_sum.a));
}

");
    out
}

/// the alpha test b4 the lighting, for what's lit and tested: the combiners' alpha alone, none when it takes a color
/// the lighting makes
fn early_alpha(c: &[u32; FRAGMENT_CONSTANTS]) -> Option<String> {
    if c[26] == 0 {
        return None;
    }
    let lit_alpha = |bit: u32| (c[30] >> bit & 1 == 0).then(|| "1.0".to_owned());
    let (mut previous, mut held, mut next) = (Some("primary.a".to_owned()), Some("0.0".to_owned()), Some("unpack_color(misc.y).a".to_owned()));
    let mut out = String::new();
    for number in 0..6 {
        let (source, operand, combiner, scale, update) = (c[number], c[6 + number], c[12 + number], c[18 + number], c[24]);
        let passes = source & 0x000F_000F == 0x000F_000F && operand & 0x700F == 0 && combiner & 0x000F_000F == 0 && scale == 0;
        if !passes {
            let input = |i: u32| -> Option<String> {
                let how = operand >> (12 + i * 4) & 7;
                let channel = ["a", "r", "g", "b"][(how >> 1) as usize];
                let whole = |name: String| Some(format!("{name}.{channel}"));
                let only = |alpha: Option<String>| if how < 2 { alpha } else { None };
                let value = match source >> (16 + i * 4) & 0xF {
                    0x0 => whole("primary".into()),
                    0x1 => only(lit_alpha(8)),
                    0x2 => only(lit_alpha(9)),
                    unit @ 0x3..=0x6 => whole(format!("textures[{}]", unit - 3)),
                    0xD => only(held.clone()),
                    0xE => whole(format!("unpack_color(tev[{}u].w)", number * 2)),
                    _ => only(previous.clone()),
                }?;
                Some(if how & 1 != 0 { format!("(1.0 - {value})") } else { value })
            };
            let op = (combiner >> 16 & 0xF).min(9);
            let made = (|| {
                let a = input(0)?;
                Some(match op {
                    _ if (combiner & 0xF).min(9) == 7 => return None,
                    0 | 6 | 7 => a,
                    1 => format!("{a} * {}", input(1)?),
                    2 => format!("min({a} + {}, 1.0)", input(1)?),
                    3 => format!("clamp({a} + {} - 0.5, 0.0, 1.0)", input(1)?),
                    4 => { let (b, d) = (input(1)?, input(2)?); format!("{a} * {d} + {b} * (1.0 - {d})") }
                    5 => format!("max({a} - {}, 0.0)", input(1)?),
                    8 => format!("min({a} * {} + {}, 1.0)", input(1)?, input(2)?),
                    _ => format!("min({a} + {}, 1.0) * {}", input(1)?, input(2)?),
                })
            })();
            previous = made.map(|made| {
                let factor = match scale >> 16 & 3 { 1 => "2.0", 2 => "4.0", _ => "1.0" };
                out.push_str(&format!("    precise float raw{number} = {made};\n    precise float alpha{number} = clamp(raw{number} * {factor}, 0.0, 1.0);\n"));
                format!("alpha{number}")
            });
        }
        held = next.clone();
        if number < 4 && update & (0x1000 << number) != 0 {
            next = previous.clone();
        }
    }
    let last = previous?;
    out.push_str(&format!("    precise float tested = floor({last} * 255.0);\n    if (!compare({}u, tested, float((misc.z >> 8) & 0xFFu))) {{\n        discard;\n    }}\n", c[27] >> 4));
    Some(out)
}

/// one combiner stage's work written out, as combine_stage comes to w/ these registers
fn stage(number: usize, c: &[u32; FRAGMENT_CONSTANTS]) -> String {
    let (source, operand, combiner, scale, update) = (c[number], c[6 + number], c[12 + number], c[18 + number], c[24]);
    let mut out = String::from("    {\n");
    let passes = source & 0x000F_000F == 0x000F_000F && operand & 0x700F == 0 && combiner & 0x000F_000F == 0 && scale == 0;
    if !passes {
        let value = |at: u32| match (source >> at) & 0xF {
            0x0 => "primary",
            0x1 => "fragment_primary",
            0x2 => "fragment_secondary",
            0x3 => "textures[0]",
            0x4 => "textures[1]",
            0x5 => "textures[2]",
            0x6 => "textures[3]",
            0xD => "held",
            0xE => "constant",
            _ => "previous",
        };
        let color = |i: u32| {
            let s = value(i * 4);
            match (operand >> (i * 4)) & 0xF {
                0x1 => format!("(vec3(1.0) - {s}.rgb)"),
                0x2 => format!("vec3({s}.a)"),
                0x3 => format!("vec3(1.0 - {s}.a)"),
                0x4 => format!("vec3({s}.r)"),
                0x5 => format!("vec3(1.0 - {s}.r)"),
                0x8 => format!("vec3({s}.g)"),
                0x9 => format!("vec3(1.0 - {s}.g)"),
                0xC => format!("vec3({s}.b)"),
                0xD => format!("vec3(1.0 - {s}.b)"),
                _ => format!("{s}.rgb"),
            }
        };
        let alpha = |i: u32| {
            let s = value(16 + i * 4);
            match (operand >> (12 + i * 4)) & 7 {
                0 => format!("{s}.a"),
                1 => format!("(1.0 - {s}.a)"),
                2 => format!("{s}.r"),
                3 => format!("(1.0 - {s}.r)"),
                4 => format!("{s}.g"),
                5 => format!("(1.0 - {s}.g)"),
                6 => format!("{s}.b"),
                _ => format!("(1.0 - {s}.b)"),
            }
        };
        let (color_op, alpha_op) = ((combiner & 0xF).min(9), ((combiner >> 16) & 0xF).min(9));
        let (a, b, d) = (color(0), color(1), color(2));
        let rgb = match color_op {
            0 => a,
            1 => format!("{a} * {b}"),
            2 => format!("min({a} + {b}, vec3(1.0))"),
            3 => format!("clamp({a} + {b} - 0.5, 0.0, 1.0)"),
            4 => format!("{a} * {d} + {b} * (vec3(1.0) - {d})"),
            5 => format!("max({a} - {b}, vec3(0.0))"),
            6 | 7 => format!("vec3(clamp(dot({a} * 2.0 - 1.0, {b} * 2.0 - 1.0), 0.0, 1.0))"),
            8 => format!("min({a} * {b} + {d}, vec3(1.0))"),
            _ => format!("min({a} + {b}, vec3(1.0)) * {d}"),
        };
        let (a, b, d) = (alpha(0), alpha(1), alpha(2));
        let alpha = match alpha_op {
            _ if color_op == 7 => "rgb.r".to_owned(),
            0 | 6 | 7 => a,
            1 => format!("{a} * {b}"),
            2 => format!("min({a} + {b}, 1.0)"),
            3 => format!("clamp({a} + {b} - 0.5, 0.0, 1.0)"),
            4 => format!("{a} * {d} + {b} * (1.0 - {d})"),
            5 => format!("max({a} - {b}, 0.0)"),
            8 => format!("min({a} * {b} + {d}, 1.0)"),
            _ => format!("min({a} + {b}, 1.0) * {d}"),
        };
        let factor = |raw: u32| match raw & 3 {
            1 => "2.0",
            2 => "4.0",
            _ => "1.0",
        };
        if (0..6).any(|i| (source >> (i * 4 + if i < 3 { 0 } else { 4 })) & 0xF == 0xE) {
            out.push_str(&format!("        vec4 constant = unpack_color(tev[{}u].w);\n", number * 2));
        }
        out.push_str(&format!("        precise vec3 rgb = {rgb};\n        precise float alpha = {alpha};\n"));
        out.push_str(&format!("        precise vec4 scaled = clamp(vec4(rgb * {}, alpha * {}), 0.0, 1.0);\n        previous = scaled;\n", factor(scale), factor(scale >> 16)));
    }
    out.push_str("    }\n    held = next_buffer;\n");
    if number < 4 {
        if update & (0x100 << number) != 0 {
            out.push_str("    next_buffer.rgb = previous.rgb;\n");
        }
        if update & (0x1000 << number) != 0 {
            out.push_str("    next_buffer.a = previous.a;\n");
        }
    }
    out
}

/// the fragment shader w/ only what one combination of constants runs, so the Switch's compiler, which takes seconds
/// over what it'd throw away anyway, never sees the rest
fn specialize(mut text: String, c: &[u32; FRAGMENT_CONSTANTS]) -> String {
    let first = text.find("    combine_stage(0u,");
    let last = text.find("    combine_stage(5u,");
    let (Some(first), Some(last)) = (first, last) else { return text };
    let Some(length) = text[last..].find('\n') else { return text };
    let stages: String = (0..6).map(|number| stage(number, c)).collect();
    text.replace_range(first..last + length + 1, &stages);
    cut(&mut text, "vec3 color_operand(", "bool compare(");
    cut(&mut text, "vec4 source_value(", "#ifdef WRITES_DEPTH");
    if c[25] & (1 << 10) == 0 {
        cut(&mut text, "float proctex_lookup(", "vec3 rotate(");
        cut(&mut text, "        textures[3] = procedural(", "    }");
    }
    if c[26] == 0 {
        cut(&mut text, "void shade(", "bool compare(");
        cut(&mut text, "        shade(textures,", "    }");
    } else {
        put(&mut text, "void shade(", "bool compare(", &shade(c));
    }
    cut(&mut text, "vec4 sample_unit(", "float lookup(");
    put(&mut text, "    if ((texture_config & 1u) != 0u) {", "    if ((texture_config & (1u << 10)) != 0u) {", &units(c));
    // the alpha test: none, as soon as the alpha is known, or where the console has it
    const TEST: &str = "    if ((alpha_test & 1u) != 0u &&";
    if c[27] == 0 {
        cut(&mut text, "    uint alpha_test = ", "    // the fog, by");
    } else if let Some(early) = early_alpha(c) {
        cut(&mut text, "    uint alpha_test = ", "    // the fog, by");
        put(&mut text, "    // w/o fragment lighting the primary", "    // w/o fragment lighting the primary", &early);
    } else {
        debug_assert!(text.contains(TEST));
    }
    if c[29] & 1 == 0 {
        cut(&mut text, "    if ((misc.x & 7u) == 5u) {", "    precise vec4 written");
    } else {
        text = text.replace("if ((misc.x & 7u) == 5u) {", "{").replace("(misc.x & 0x10000u) != 0u", if c[29] & 2 != 0 { "true" } else { "false" });
    }
    text
}

fn source(text: &str, constants: Option<&[u32; FRAGMENT_CONSTANTS]>) -> String {
    let mut out = String::from("#version 430 core\n");
    if constants.is_some_and(|c| c[28] & 4 != 0) {
        out.push_str("#define WRITES_DEPTH 1\n");
    }
    // nothing thrown away and no depth of its own: what's hidden is out b4 any of it is shaded
    if constants.is_some_and(|c| c[27] == 0 && c[28] & 4 == 0) {
        out.push_str("layout(early_fragment_tests) in;\n");
    }
    for line in text.lines() {
        if line.starts_with("#version") {
            continue;
        }
        // Mesa 20.1 refuses precise on what a function returns
        let line = match line.strip_prefix("precise ") {
            Some(rest) if rest.ends_with('{') => rest,
            _ => line,
        };
        if let Some((number, declaration)) = line.strip_prefix("layout(constant_id = ").and_then(|rest| rest.split_once(") const uint ")) {
            let number: usize = number.parse().unwrap_or(usize::MAX);
            let name = declaration.split_whitespace().next().unwrap_or("");
            let value = constants.and_then(|c| c.get(number)).copied().unwrap_or(0);
            out.push_str(&format!("const uint {name} = {value}u;\n"));
            continue;
        }
        out.push_str(&line.replace("set = 0, ", ""));
        out.push('\n');
    }
    match constants {
        // the whole of it w/ this set, to compare
        Some(c) if std::env::var_os("ACNL_WHOLE_SHADERS").is_none() => specialize(out, c),
        _ => out,
    }
}

fn compare(compare: Compare) -> u32 {
    match compare {
        Compare::Never => glow::NEVER,
        Compare::Always => glow::ALWAYS,
        Compare::Equal => glow::EQUAL,
        Compare::NotEqual => glow::NOTEQUAL,
        Compare::Less => glow::LESS,
        Compare::LessOrEqual => glow::LEQUAL,
        Compare::Greater => glow::GREATER,
        Compare::GreaterOrEqual => glow::GEQUAL,
    }
}

fn stencil_op(op: StencilOp) -> u32 {
    match op {
        StencilOp::Keep => glow::KEEP,
        StencilOp::Zero => glow::ZERO,
        StencilOp::Replace => glow::REPLACE,
        StencilOp::IncrementSaturate => glow::INCR,
        StencilOp::DecrementSaturate => glow::DECR,
        StencilOp::Invert => glow::INVERT,
        StencilOp::IncrementWrap => glow::INCR_WRAP,
        StencilOp::DecrementWrap => glow::DECR_WRAP,
    }
}

fn logic_op(op: LogicOp) -> u32 {
    match op {
        LogicOp::Clear => glow::CLEAR,
        LogicOp::And => glow::AND,
        LogicOp::AndReverse => glow::AND_REVERSE,
        LogicOp::Copy => glow::COPY,
        LogicOp::Set => glow::SET,
        LogicOp::CopyInverted => glow::COPY_INVERTED,
        LogicOp::Noop => glow::NOOP,
        LogicOp::Invert => glow::INVERT,
        LogicOp::Nand => glow::NAND,
        LogicOp::Or => glow::OR,
        LogicOp::Nor => glow::NOR,
        LogicOp::Xor => glow::XOR,
        LogicOp::Equivalent => glow::EQUIV,
        LogicOp::AndInverted => glow::AND_INVERTED,
        LogicOp::OrReverse => glow::OR_REVERSE,
        LogicOp::OrInverted => glow::OR_INVERTED,
    }
}

/// the PICA numbers its blend factors in this order, 15 being one
fn factor(raw: u32) -> u32 {
    const FACTORS: [u32; 16] = [
        glow::ZERO,
        glow::ONE,
        glow::SRC_COLOR,
        glow::ONE_MINUS_SRC_COLOR,
        glow::DST_COLOR,
        glow::ONE_MINUS_DST_COLOR,
        glow::SRC_ALPHA,
        glow::ONE_MINUS_SRC_ALPHA,
        glow::DST_ALPHA,
        glow::ONE_MINUS_DST_ALPHA,
        glow::CONSTANT_COLOR,
        glow::ONE_MINUS_CONSTANT_COLOR,
        glow::CONSTANT_ALPHA,
        glow::ONE_MINUS_CONSTANT_ALPHA,
        glow::SRC_ALPHA_SATURATE,
        glow::ONE,
    ];
    FACTORS[(raw & 0xF) as usize]
}

fn equation(raw: u32) -> u32 {
    match raw & 7 {
        1 => glow::FUNC_SUBTRACT,
        2 => glow::FUNC_REVERSE_SUBTRACT,
        3 => glow::MIN,
        4 => glow::MAX,
        _ => glow::FUNC_ADD,
    }
}

fn bytes_of<T: Copy>(values: &[T]) -> &[u8] {
    // SAFETY: plain numbers w/o padding, read as their bytes
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}

/// what a translated program reads: its block, laid out as std430 has it, and the registers of each vertex
fn shading_words(words: &mut Vec<u32>, shading: &Shading, depth_map: super::DepthMap) {
    let unit = shading.unit;
    words.clear();
    words.extend(unit.float_uniforms.as_flattened().iter().map(|value| value.to_bits()));
    for [count, start, step, _] in unit.int_uniforms {
        words.extend([count as u32, start as u32, step as i8 as u32, 0]);
    }
    words.extend([unit.bool_uniforms as u32, unit.entry_point, shading.flip as u32, 0]);
    words.extend(shading.semantics);
    words.extend([depth_map.scale.to_bits(), depth_map.offset.to_bits(), 0, 0]);
    let (x, y, width, height) = shading.viewport;
    words.extend([x, y, width, height].map(f32::to_bits));
    // (what decoding took once)
    words.resize(words.len() + INPUT_REGISTERS * 4, 0);
    match shading.inputs {
        Inputs::Raw(raw) => words.extend(raw.defaults.as_flattened().iter().map(|value| value.to_bits())),
        Inputs::Decoded(_) => words.resize(words.len() + INPUT_REGISTERS * 4, 0),
    }
}

/// the registers the program reads of each vertex, one after the other, and how they lie
fn decoded(unit: &ShaderUnit, vertices: &[[Vec4; INPUT_REGISTERS]], out: &mut Vec<f32>) -> (Format, i32) {
    let read = unit.inputs_read();
    let mut format = [0; INPUT_REGISTERS];
    let mut registers = Vec::with_capacity(INPUT_REGISTERS);
    for register in (0..INPUT_REGISTERS).filter(|r| read & (1 << r) != 0) {
        format[register] = attribute(0, registers.len() as u32 * 16, 3, 4);
        registers.push(register);
    }
    out.clear();
    for vertex in vertices {
        for &register in &registers {
            out.extend_from_slice(&vertex[register]);
        }
    }
    if out.is_empty() {
        out.extend([0.0; 4]);
    }
    (format, registers.len() as i32 * 16)
}

/// how the title's own arrays lie
fn raw_format(unit: &ShaderUnit, raw: &RawInputs) -> Format {
    let read = unit.inputs_read();
    std::array::from_fn(|register| match raw.fields[register] {
        _ if read & (1 << register) == 0 => 0,
        Some((array, offset, ty, count)) => attribute(array, offset, ty, count),
        None => attribute(DEFAULTS_BINDING, register as u32 * 16, 3, 4),
    })
}

impl Gl {
    /// the context has to be current on this thread, which is the only one that may draw
    pub(crate) fn new(loader: &mut dyn FnMut(&std::ffi::CStr) -> *const c_void) -> Result<(Gl, String), String> {
        // SAFETY: the loader gives the current context's functions
        unsafe {
            let found = |loader: &mut dyn FnMut(&std::ffi::CStr) -> *const c_void, name: &std::ffi::CStr| {
                let function = loader(name);
                if function.is_null() { Err(format!("no {name:?}")) } else { Ok(function) }
            };
            // SAFETY: both have the signatures GL 4.3 and ARB_clip_control give them
            let set_logic_op = std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32)>(found(loader, c"glLogicOp")?);
            let clip_control = std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32, u32)>(found(loader, c"glClipControl")?);
            let gl = glow::Context::from_loader_function_cstr(|name| loader(name));
            let name = format!("{}, {}", gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION));
            let blank = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(blank));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, 1, 1);
            let vertex_array = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vertex_array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            for location in 0..6 {
                gl.enable_vertex_attrib_array(location);
                gl.vertex_attrib_pointer_f32(location, 4, glow::FLOAT, false, 96, location as i32 * 16);
            }
            let indices = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
            let clocks = Clocks::new(&gl);
            let hone = upright_with(&gl, HONE_FRAGMENT).map_err(|error| log::warn!("sem figuras refeitas, {error}")).ok().map(|made| (made.0, gl.get_uniform_location(made.0, "how")));
            let (uniforms, tables) = (gl.create_buffer()?, gl.create_buffer()?);
            // NDC z from 0 to 1 and window row 0 at NDC -1, like the Vulkan path's images
            clip_control(glow::LOWER_LEFT, glow::ZERO_TO_ONE);
            // SAFETY: the signatures GL 4.3 gives them
            let pipelines = {
                let generate = std::mem::transmute::<*const c_void, unsafe extern "system" fn(i32, *mut u32)>(found(loader, c"glGenProgramPipelines")?);
                Pipelines {
                    bind: std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32)>(found(loader, c"glBindProgramPipeline")?),
                    stages: std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32, u32, u32)>(found(loader, c"glUseProgramStages")?),
                    parameter: std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32, u32, i32)>(found(loader, c"glProgramParameteri")?),
                    generate,
                    kept: std::cell::RefCell::new(None),
                }
            };
            let offsets = [depth_offset(&gl, glow::DEPTH24_STENCIL8), depth_offset(&gl, glow::DEPTH_COMPONENT16)];
            let probe = match std::env::var_os("ACNL_FRAG_TEST") {
                Some(_) => Some([compiled(&gl, &pipelines, glow::FRAGMENT_SHADER, PROBE_PLAIN, false)?, compiled(&gl, &pipelines, glow::FRAGMENT_SHADER, PROBE_TEXTURE, false)?]),
                None => None,
            };
            let placed = source(VERTEX, None).replace("#version 430 core\n", "#version 430 core\nout gl_PerVertex { vec4 gl_Position; };\n");
            let placed_vertex = separate(&gl, &pipelines, glow::VERTEX_SHADER, &placed)?;
            let (shading, shader_inputs) = (gl.create_buffer()?, gl.create_buffer()?);
            gl.disable(glow::DITHER);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::DEPTH_CLAMP);
            gl.enable(glow::SCISSOR_TEST);
            let upright = upright(&gl)?;
            let crisp = upright_with(&gl, CRISP_FRAGMENT).map_err(|error| log::warn!("sem o filtro nitido, {error}")).ok().map(|made| made.0);
            let ring = match std::env::var_os("ACNL_OLD_BUFFERS") {
                Some(_) => None,
                None => Ring::new(&gl).map_err(|error| log::warn!("{error}")).ok(),
            };
            let this = Gl {
                placing: [Some(upright.0), crisp].map(|program| ["rows", "across", "inside"].map(|name| gl.get_uniform_location(program?, name))),
                crisp,
                hone,
                honed_bytes: 0,
                plate: None,
                plate_left: 0,
                upright,
                gl,
                set_logic_op,
                pipelines,
                placed_vertex,
                vertex_programs: HashMap::new(),
                shading,
                shader_inputs,
                ring,
                shades: std::env::var_os("ACNL_CPU_VERTICES").is_none(),
                drawn: [0; 2],
                formats: HashMap::new(),
                decodes: std::env::var_os("ACNL_DECODE").is_some(),
                last_block: Block::default(),
                last_shading: Block::default(),
                floats: Vec::new(),
                flat: Flat::default(),
                shading_data: Vec::new(),
                uniform_words: Vec::new(),
                moved: Vec::new(),
                times: Times::default(),
                cache: None,
                busy: None,
                pending: Vec::new(),
                pairs: HashMap::new(),
                strayed: true,
                probe,
                offsets,
                counts: Counts::default(),
                clocks,
                compiled: 0,
                eyes: Eyes::default(),
                scale: 1,
                took: [0.0; 3],
                trace: std::env::var_os("ACNL_TRACE").is_some(),
                glimpse: None,
                copies: HashMap::new(),
                alone: HashMap::new(),
                surfaces: Vec::new(),
                framebuffers: HashMap::new(),
                programs: HashMap::new(),
                textures: HashMap::new(),
                samplers: HashMap::new(),
                blank,
                vertex_array,
                vertices,
                indices,
                uniforms,
                tables,
                tables_held: None,
                tables_marks: Box::new([(u64::MAX, 0, [0; 2]); crate::lighting::TABLES]),
                tables_kept: HashMap::new(),
                draws: 0,
            };
            Ok((this, name))
        }
    }

    /// compiles every setup the file holds and keeps adding to it, saying how many and how long
    pub(crate) fn use_cache(&mut self, path: std::path::PathBuf) -> String {
        let start = Instant::now();
        // a run that never got past its first frames leaves this behind, what it loaded isn't tried again
        let (busy, binaries) = (path.with_extension("busy"), path.with_extension("programs"));
        if busy.exists() {
            log::warn!("os shaders prontos nao passaram da abertura anterior, serao refeitos");
            let _ = std::fs::remove_file(&binaries);
            let _ = std::fs::remove_file(&busy);
        }
        // SAFETY: plain queries
        let (formats, whose) = unsafe { (self.gl.get_parameter_i32(glow::NUM_PROGRAM_BINARY_FORMATS), self.gl.get_parameter_string(glow::VERSION)) };
        if formats > 0 && std::env::var_os("ACNL_NO_KEPT").is_none() {
            let kept = Kept::open(binaries, &whose);
            if !kept.held.is_empty() {
                let _ = std::fs::write(&busy, b"");
                self.busy = Some((busy, 0));
            }
            *self.pipelines.kept.borrow_mut() = Some(kept);
        }
        let bytes = std::fs::read(&path).unwrap_or_default();
        let bytes = match bytes.strip_prefix(&SETUPS_MAGIC[..]) {
            // cut short, what's added would never line up
            Some(setups) if setups.len() % (FRAGMENT_CONSTANTS * 4) != 0 => {
                let whole = setups.len() / (FRAGMENT_CONSTANTS * 4) * (FRAGMENT_CONSTANTS * 4);
                let _ = std::fs::write(&path, &bytes[..SETUPS_MAGIC.len() + whole]);
                setups[..whole].to_vec()
            }
            Some(setups) => setups.to_vec(),
            None => {
                if !bytes.is_empty() {
                    log::info!("shaders.bin de outra versao ({} bytes): a lista recomeca, os shaders serao feitos de novo", bytes.len());
                }
                let _ = std::fs::write(&path, SETUPS_MAGIC);
                Vec::new()
            }
        };
        let opened = start.elapsed();
        let (mut made, mut learned) = (0, Vec::new());
        for record in bytes.chunks_exact(FRAGMENT_CONSTANTS * 4).filter(|_| self.probe.is_none()) {
            let mut fragment = [0u32; FRAGMENT_CONSTANTS];
            for (word, bytes) in fragment.iter_mut().zip(record.chunks_exact(4)) {
                *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            }
            if fragment[30] >> 4 & 15 > 8 {
                continue;
            }
            let ready = self.pipelines.kept.borrow().as_ref().is_some_and(|kept| kept.known.get(&fragment).is_some_and(|hash| kept.held.contains_key(hash)));
            if ready {
                self.pending.push(fragment);
                continue;
            }
            // SAFETY: the context is current
            if let Ok(program) = unsafe { fragment_program(&self.gl, &self.pipelines, &fragment, &mut learned) } {
                self.programs.insert(fragment, Some(program));
                self.compiled += 1;
                made += 1;
            }
        }
        // the last come first out
        self.pending.reverse();
        learn(&self.pipelines, &learned);
        let fragments = start.elapsed();
        // the vertex shaders kept beside them
        let kept = std::fs::read(path.with_extension("vs")).unwrap_or_default();
        let mut rest = &kept[..];
        while rest.len() >= VERTEX_RECORD {
            let word = |at: usize| u32::from_le_bytes([rest[at], rest[at + 1], rest[at + 2], rest[at + 3]]);
            let fingerprint = u64::from(word(0)) | u64::from(word(4)) << 32;
            let key: VertexKey = (fingerprint, word(8), std::array::from_fn(|i| word(12 + 4 * i)));
            let length = word(VERTEX_RECORD - 4) as usize;
            let Some(text) = rest.get(VERTEX_RECORD..VERTEX_RECORD + length).and_then(|text| std::str::from_utf8(text).ok()) else { break };
            // SAFETY: the context is current
            let at = Instant::now();
            if let Ok(program) = unsafe { separate(&self.gl, &self.pipelines, glow::VERTEX_SHADER, &slim(text.to_owned())) } {
                log::info!("shader de vertices da entrada {}: {:.1?}", key.1, at.elapsed());
                self.vertex_programs.insert(key, Some(program));
                made += 1;
            }
            rest = &rest[VERTEX_RECORD + length..];
        }
        self.cache = Some(path);
        let mut kept = self.pipelines.kept.borrow_mut();
        let ready = kept.as_mut().map_or("nenhum pronto".to_owned(), |kept| {
            kept.save();
            format!("{} ja prontos em {:.1?} no driver, {} recusados", kept.used, kept.loading, kept.refused)
        });
        format!("{made} shaders em {:.1?} (arquivos em {opened:.1?}, os de fragmento ate {fragments:.1?}), {ready}, {} para carregar com o jogo aberto, formatos binarios: {formats}, deslocamento de profundidade {:?}", start.elapsed(), self.pending.len(), self.offsets)
    }

    pub(crate) fn report(&mut self) -> String {
        let t = std::mem::take(&mut self.times);
        let s = |d: Duration| d.as_secs_f64();
        let ([scene, window], most) = self.clocks.take(&self.gl);
        self.took = [scene, window, most];
        let [gpu, cpu] = std::mem::take(&mut self.drawn);
        let full = self.ring.as_mut().map_or(Duration::ZERO, |ring| std::mem::take(&mut ring.waited));
        format!(
            "gl: vertices na placa {gpu} desenhos, no processador {cpu} | shaders novos {} {:.2}s | leituras {} {:.2}s + converter {:.2}s | cargas {} {:.2}s | copias na placa {} | limpezas {} | transferencias {} | texturas {} {:.2}s | tabelas novas {} | do segundo olho {} | figuras refeitas {} ({} MiB) | espera por espaco {:.2}s | uma imagem na placa {:.1} ms em {}x | desenhos {:.2}s (dados {:.2}s, comando {:.2}s, {})",
            t.links, s(t.link), t.reads, s(t.read), s(t.tile), t.loads, s(t.load), t.copies, t.clears, t.transfers, t.textures, s(t.texture), t.tables, t.unseen, t.honed, self.honed_bytes >> 20, s(full), scene, self.scale, s(t.draw), s(t.data), s(t.call), if self.ring.is_some() { "um buffer" } else { "um por desenho" }
        ) + &format!(
            "\nplaca: cena {scene:.1} ms por imagem (pior {most:.1}), janela {window:.1} ms, {} | {} | variantes de shader {} ({} compiladas nesta abertura){}",
            self.clocks.said(), self.counts.take(), self.programs.len() + self.pending.len(), self.compiled,
            if self.probe.is_some() { " | TESTE frag_test.txt" } else { "" },
        )
    }

    /// a framebuffer w/ just this texture
    fn alone(&mut self, texture: glow::Texture, kind: Kind) -> Result<glow::Framebuffer, String> {
        if let Some(&framebuffer) = self.alone.get(&texture) {
            return Ok(framebuffer);
        }
        let attachment = match kind {
            Kind::Color(_) => glow::COLOR_ATTACHMENT0,
            Kind::Depth(2) => glow::DEPTH_ATTACHMENT,
            Kind::Depth(_) => glow::DEPTH_STENCIL_ATTACHMENT,
        };
        // SAFETY: plain object creation
        let framebuffer = unsafe {
            let framebuffer = self.gl.create_framebuffer()?;
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            self.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, attachment, glow::TEXTURE_2D, Some(texture), 0);
            framebuffer
        };
        self.alone.insert(texture, framebuffer);
        Ok(framebuffer)
    }

    /// the buffer a texture is whole rows of, and which row it starts on, when the GPU has it as new as memory or newer
    fn source_of(&self, texture: &super::DrawnTexture) -> Option<(usize, u32)> {
        // the others keep fewer bits than the GPU's copy, which a texture's alpha would show
        if !matches!(texture.format, ColorFormat::Rgba8 | ColorFormat::Rgb8 | ColorFormat::Rgb565) {
            return None;
        }
        self.surfaces.iter().enumerate().find_map(|(index, s)| {
            let fits = s.valid && !s.linear && s.width == texture.width && s.kind == Kind::Color(texture.format);
            fits.then(|| s.row_at(texture.addr, texture.height)).flatten().map(|row| (index, row))
        })
    }

    pub(super) fn holds(&self, texture: &super::DrawnTexture) -> bool {
        self.source_of(texture).is_some()
    }

    /// a texture's copy of the buffer it was drawn into, made again once that changed
    fn copied(&mut self, wanted: &super::DrawnTexture) -> Result<glow::Texture, String> {
        let (source, row) = self.source_of(wanted).ok_or("the buffer a texture was drawn into is gone")?;
        let (version, from, kind, tall) = (self.surfaces[source].version, self.surfaces[source].texture, self.surfaces[source].kind, self.surfaces[source].height as i32);
        let scale = self.surfaces[source].scale;
        // at another size it needs another texture
        if self.copies.get(wanted).is_some_and(|copy| copy.scale != scale) {
            if let Some(old) = self.copies.remove(wanted) {
                // SAFETY: nothing draws w/ them any more
                unsafe {
                    if let Some(framebuffer) = self.alone.remove(&old.texture) {
                        self.gl.delete_framebuffer(framebuffer);
                    }
                    self.gl.delete_texture(old.texture);
                }
            }
        }
        let used = self.draws;
        if let Some(copy) = self.copies.get_mut(wanted) {
            if (copy.source, copy.version) == (source, version) {
                copy.used = used;
                return Ok(copy.texture);
            }
        } else {
            if self.copies.len() >= 32 {
                if let Some((&oldest, _)) = self.copies.iter().min_by_key(|(_, copy)| copy.used) {
                    if let Some(old) = self.copies.remove(&oldest) {
                        // SAFETY: nothing draws w/ them any more
                        unsafe {
                            if let Some(framebuffer) = self.alone.remove(&old.texture) {
                                self.gl.delete_framebuffer(framebuffer);
                            }
                            self.gl.delete_texture(old.texture);
                        }
                    }
                }
            }
            // SAFETY: plain object creation
            let texture = unsafe {
                let texture = self.gl.create_texture()?;
                self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                self.gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, (wanted.width * scale) as i32, (wanted.height * scale) as i32);
                if wanted.format != ColorFormat::Rgba8 {
                    self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_SWIZZLE_A, glow::ONE as i32);
                }
                texture
            };
            self.copies.insert(*wanted, Copied { texture, scale, source, version, used });
        }
        let texture = self.copies[wanted].texture;
        let (read, draw) = (self.alone(from, kind)?, self.alone(texture, kind)?);
        let (width, height, first) = ((wanted.width * scale) as i32, (wanted.height * scale) as i32, (tall - row as i32) * scale as i32);
        // SAFETY: both rectangles lie inside their textures
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(read));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(draw));
            gl.disable(glow::SCISSOR_TEST);
            gl.color_mask(true, true, true, true);
            // a texture's rows run from the top, the buffer's from the bottom
            gl.blit_framebuffer(0, first, width, first - height, 0, 0, width, height, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.enable(glow::SCISSOR_TEST);
        }
        if let Some(copy) = self.copies.get_mut(wanted) {
            (copy.source, copy.version, copy.used) = (source, version, used);
        }
        self.times.copies += 1;
        Ok(texture)
    }

    /// after a fill: a buffer it covered whole gets the same value on the GPU, w/o reading memory back in
    pub(crate) fn filled<M: GpuMemory>(&mut self, memory: &mut M, addr: u32, len: u32) {
        for index in 0..self.surfaces.len() {
            let surface = &self.surfaces[index];
            let covered = addr <= surface.addr && u64::from(addr) + u64::from(len) >= u64::from(surface.addr) + u64::from(surface.len());
            if surface.valid || !covered {
                continue;
            }
            let (kind, texture, bpp) = (surface.kind, surface.texture, surface.kind.bytes() as usize);
            let mut first = [0u8; 16];
            memory.read(surface.addr, &mut first[..bpp * 4]);
            let pixel = &first[..bpp];
            // a pattern that doesn't repeat every pixel is left to the next draw's load
            if first[..bpp * 4].chunks_exact(bpp).any(|other| other != pixel) {
                continue;
            }
            let Ok(framebuffer) = self.alone(texture, kind) else { return };
            // SAFETY: the framebuffer holds just this texture
            unsafe {
                let gl = &self.gl;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
                gl.disable(glow::SCISSOR_TEST);
                gl.color_mask(true, true, true, true);
                gl.depth_mask(true);
                gl.stencil_mask(0xFF);
                match kind {
                    Kind::Color(format) => {
                        let rgba = format.decode(pixel).map(|c| f32::from(c) / 255.0);
                        gl.clear_buffer_f32_slice(glow::COLOR, 0, &rgba);
                    }
                    Kind::Depth(2) => {
                        let depth = u16::from_le_bytes([pixel[0], pixel[1]]);
                        gl.clear_buffer_f32_slice(glow::DEPTH, 0, &[f32::from(depth) / 65535.0]);
                    }
                    Kind::Depth(bytes) => {
                        let depth = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], 0]);
                        let stencil = if bytes == 4 { i32::from(pixel[3]) } else { 0 };
                        gl.clear_buffer_depth_stencil(glow::DEPTH_STENCIL, 0, (f64::from(depth) / 16_777_215.0) as f32, stencil);
                    }
                }
                gl.enable(glow::SCISSOR_TEST);
            }
            self.surfaces[index].valid = true;
            self.surfaces[index].loaded = false;
            self.surfaces[index].version += 1;
            self.times.clears += 1;
        }
    }

    /// memory gets what the GPU drew over a range, and whatever is there is read again b4 the next draw into it,
    /// as whoever asked may be about to write it
    pub(crate) fn sync<M: GpuMemory>(&mut self, memory: &mut M, addr: u32, len: u32) {
        for index in 0..self.surfaces.len() {
            if self.surfaces[index].overlaps(addr, len) {
                self.write_back(memory, index);
                self.surfaces[index].valid = false;
            }
        }
    }

    /// a fill is about to write a range, a buffer it covers whole needn't come back first
    pub(crate) fn before_fill<M: GpuMemory>(&mut self, memory: &mut M, addr: u32, len: u32) {
        for index in 0..self.surfaces.len() {
            let surface = &self.surfaces[index];
            if !surface.overlaps(addr, len) {
                continue;
            }
            if addr <= surface.addr && u64::from(addr) + u64::from(len) >= u64::from(surface.addr) + u64::from(surface.len()) {
                self.surfaces[index].dirty = false;
            } else {
                self.write_back(memory, index);
            }
            self.surfaces[index].valid = false;
        }
    }

    /// a display transfer out of a buffer the GPU holds into a linear one, done on the GPU, false for the CPU to do it
    /// rows count in memory's order: input row y goes to output row y, or height - 1 - y flipped
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn display_transfer<M: GpuMemory>(
        &mut self,
        memory: &mut M,
        input: u32,
        input_width: u32,
        input_format: ColorFormat,
        output: u32,
        (output_width, output_height): (u32, u32),
        output_format: ColorFormat,
        (width, height): (u32, u32),
        (scale_x, scale_y): (u32, u32),
        flip: bool,
    ) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        let kind = Kind::Color(input_format);
        let Some((source, first)) = self.surfaces.iter().enumerate().find_map(|(index, s)| {
            let fits = s.valid && !s.linear && s.width == input_width && s.kind == kind;
            fits.then(|| s.row_at(input, height * scale_y)).flatten().map(|first| (index, first))
        }) else {
            return false;
        };
        if height * scale_y < 400 {
            self.clocks.end(&self.gl, SCENE);
            self.counts.picture();
        }
        if !self.eyes.copy(self.surfaces[source].addr, output, height * scale_y >= 400) {
            return true;
        }
        // the texture row just past the input's first
        let (from, rows) = (self.surfaces[source].texture, self.surfaces[source].height as i32 - first as i32);
        // what the copy leaves out keeps what was there
        let whole = width == output_width && height == output_height;
        let Ok(target) = self.surface(memory, output, output_width, output_height, Kind::Color(output_format), true, !whole) else {
            return false;
        };
        let (to, from_kind, to_kind) = (self.surfaces[target].texture, self.surfaces[source].kind, self.surfaces[target].kind);
        let (Ok(read), Ok(draw)) = (self.alone(from, from_kind), self.alone(to, to_kind)) else { return false };
        let (copy_width, copied) = ((width * scale_x) as i32, (height * scale_y) as i32);
        let (source_rows, target_rows) = match flip {
            false => ((rows, rows - copied), (0, height as i32)),
            true => ((rows - copied, rows), ((output_height - height) as i32, output_height as i32)),
        };
        if whole {
            self.surfaces[target].scale = self.surfaces[source].scale.min(self.surfaces[target].room);
            self.surfaces[target].loaded = false;
        }
        let (big, out) = (self.surfaces[source].scale as i32, self.surfaces[target].scale as i32);
        if height * scale_y < 400 {
            // between two pictures
            self.scale = SCALE.load(std::sync::atomic::Ordering::Relaxed).clamp(1, MOST_SCALE);
        }
        // SAFETY: both rectangles lie inside their textures
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(read));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(draw));
            gl.disable(glow::SCISSOR_TEST);
            gl.color_mask(true, true, true, true);
            // halving w/ linear filtering samples between the two texels, which averages them
            let filter = if (scale_x, scale_y) == (1, 1) && big == out { glow::NEAREST } else { glow::LINEAR };
            gl.blit_framebuffer(0, source_rows.0 * big, copy_width * big, source_rows.1 * big, 0, target_rows.0 * out, width as i32 * out, target_rows.1 * out, glow::COLOR_BUFFER_BIT, filter);
            gl.enable(glow::SCISSOR_TEST);
        }
        self.surfaces[target].valid = true;
        self.surfaces[target].dirty = true;
        self.surfaces[target].version += 1;
        self.times.transfers += 1;
        true
    }

    /// puts the screen a buffer holds upright into a rectangle (x, y, width, height, from the bottom left) of a
    /// framebuffer, the window's when none, false when the GPU doesn't have that buffer newest
    /// stride is the buffer's width in pixels, columns how many the screen has
    /// ms the GPU took for the longest picture since this was last asked, 0 when none was measured
    pub(crate) fn lately(&mut self) -> f64 {
        f64::from(std::mem::take(&mut self.clocks.lately)) / 1e6
    }

    /// this frame's camera, when it's known better than the title tells. See Flat::exact
    pub(crate) fn look(&mut self, look: Option<[f32; 5]>) {
        let looks = &mut self.flat.looks;
        match look {
            Some(look) => {
                looks.retain(|old| (old[0] - look[0]).abs() > 0.004);
                looks.push_back(look);
                if looks.len() > 12 { looks.pop_front(); }
            }
            None if !looks.is_empty() => { looks.pop_front(); }
            None => {}
        }
    }

    /// the town laid out flat, from 0 for as the title has it to 1; `away`: how far its camera is from what it looks at
    pub(crate) fn flatten(&mut self, much: f32, away: f32, round: f32) {
        self.flat.squares = [0, self.flat.squares[0]];
        if self.flat.round != round {
            self.flat.round = round;
            self.flat.camera.clear();
        }
        self.flat.town = self.flat.town.saturating_sub(1);
        if (self.flat.much, self.flat.away) != (much, away) {
            (self.flat.much, self.flat.away) = (much, away);
            self.flat.camera.clear();
        }
    }

    pub(crate) fn present(&mut self, addr: u32, stride: u32, columns: u32, target: Option<glow::Framebuffer>, [x, y, width, height]: [i32; 4]) -> bool {
        let Some((surface, first)) = self.surfaces.iter().find_map(|s| {
            let fits = s.valid && s.linear && s.width == stride;
            fits.then(|| s.row_at(addr, columns)).flatten().map(|first| (s, first))
        }) else {
            return false;
        };
        let (mut program, vertex_array, sampler) = self.upright;
        let mut placing = &self.placing[0];
        if let (Some(crisp), true) = (self.crisp, columns == 400 && height >= 480) {
            (program, placing) = (crisp, &self.placing[1]);
        }
        self.strayed = true;
        self.eyes.show(addr);
        // a few ms of them per screen, so none of it shows
        let began = Instant::now();
        while let Some(setup) = self.pending.pop() {
            if self.programs.contains_key(&setup) {
                continue;
            }
            // SAFETY: the context is current
            if let Ok(program) = unsafe { fragment_program(&self.gl, &self.pipelines, &setup, &mut Vec::new()) } {
                self.programs.insert(setup, Some(program));
            }
            if self.pending.is_empty() {
                let kept = self.pipelines.kept.borrow();
                let loading = kept.as_ref().map_or(Duration::ZERO, |kept| kept.loading);
                log::info!("shaders prontos todos carregados, {loading:.1?} no driver");
            }
            if began.elapsed() >= Duration::from_millis(4) {
                break;
            }
        }
        // past the first screens: what was loaded works
        if let Some((busy, shown)) = &mut self.busy {
            *shown += 1;
            if *shown > 120 && self.pending.is_empty() {
                let _ = std::fs::remove_file(busy);
                self.busy = None;
            }
        }
        // SAFETY: the context is current and every object ours
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            for state in [glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::BLEND, glow::COLOR_LOGIC_OP, glow::CULL_FACE] {
                gl.disable(state);
            }
            gl.color_mask(true, true, true, true);
            gl.viewport(x, y, width, height);
            gl.use_program(Some(program));
            let part = surface.scale as f32 / surface.room as f32;
            let tall = surface.height as f32 / part;
            gl.uniform_2_f32(placing[0].as_ref(), first as f32 / tall, columns as f32 / tall);
            // the texture's rest holds something else
            let end = |size: u32| ((size * surface.scale) as f32 - 0.5) / (size * surface.room) as f32;
            gl.uniform_2_f32(placing[2].as_ref(), end(surface.width), end(surface.height));
            // both screens are 240 tall, the buffer's rows may be longer
            gl.uniform_1_f32(placing[1].as_ref(), 240.0 / stride as f32 * part);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(surface.texture));
            gl.bind_sampler(0, Some(sampler));
            gl.bind_vertex_array(Some(vertex_array));
            let timed = target.is_none() && columns == 400 && self.clocks.begin(gl, WINDOW);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            if timed {
                self.clocks.end(gl, WINDOW);
            }
            gl.bind_sampler(0, None);
            gl.enable(glow::SCISSOR_TEST);
        }
        true
    }

    /// starts copying a screen where the CPU can read it later, w/o waiting for the GPU, false when it hasn't that screen
    /// one under way is left to finish first
    pub(crate) fn glimpse(&mut self, addr: u32, stride: u32, columns: u32, rows: u32) -> bool {
        if self.glimpse.as_ref().is_some_and(|glimpse| glimpse.wait.is_some()) {
            return true;
        }
        let size = (columns * rows * 4) as i32;
        // SAFETY: a texture, framebuffer and buffer of our own
        unsafe {
            if self.glimpse.is_none() {
                let gl = &self.gl;
                let (Ok(texture), Ok(framebuffer), Ok(buffer)) = (gl.create_texture(), gl.create_framebuffer(), gl.create_buffer()) else { return false };
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, columns as i32, rows as i32);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
                let take = match std::env::var_os("ACNL_READ_PIXELS") {
                    Some(_) => None,
                    None => upright_with(gl, TAKE_FRAGMENT).map_err(|error| log::warn!("a segunda tela vai ser lida do jeito antigo, {error}")).ok().map(|made| made.0),
                };
                let take = take.and_then(|program| {
                    // GL_MAP_READ_BIT, GL_MAP_PERSISTENT_BIT and GL_MAP_COHERENT_BIT
                    let access = 0x1 | 0x40 | 0x80;
                    gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
                    gl.buffer_storage(glow::PIXEL_PACK_BUFFER, size / 2 + 4, None, access);
                    let map = gl.map_buffer_range(glow::PIXEL_PACK_BUFFER, 0, size / 2 + 4, access);
                    gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
                    // the screen's size never changes, set once
                    gl.use_program(Some(program));
                    gl.uniform_1_u32(gl.get_uniform_location(program, "wide").as_ref(), columns);
                    gl.uniform_1_u32(gl.get_uniform_location(program, "tall").as_ref(), rows);
                    gl.use_program(None);
                    (!map.is_null()).then_some((program, map as *const u16))
                });
                let buffer = if take.is_some() { buffer } else {
                    let Ok(buffer) = gl.create_buffer() else { return false };
                    gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
                    gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, size, glow::STREAM_READ);
                    gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
                    buffer
                };
                let (Ok(other), Ok(sink)) = (gl.create_texture(), gl.create_framebuffer()) else { return false };
                gl.bind_texture(glow::TEXTURE_2D, Some(other));
                gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, columns as i32, rows as i32);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(sink));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(other), 0);
                let number = (take.and_then(|(program, _)| gl.get_uniform_location(program, "number")), 0);
                self.glimpse = Some(Glimpse { framebuffer, texture, take, sink, buffer, wait: None, number });
            }
            let Some((framebuffer, texture, take, sink, buffer)) = self.glimpse.as_ref().map(|g| (g.framebuffer, g.texture, g.take, g.sink, g.buffer)) else { return false };
            if !self.present(addr, stride, columns, Some(framebuffer), [0, 0, columns as i32, rows as i32]) {
                return false;
            }
            let at = Instant::now();
            let gl = &self.gl;
            let Some(glimpse) = &mut self.glimpse else { return false };
            if let Some((take, _)) = take {
                gl.viewport(0, 0, columns as i32 / 2, rows as i32);
                // reading pixels into a buffer has the Switch's driver wait for the GPU
                gl.use_program(Some(take));
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(sink));
                gl.disable(glow::SCISSOR_TEST);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.bind_buffer_base(glow::SHADER_STORAGE_BUFFER, 7, Some(buffer));
                gl.uniform_1_u32(glimpse.number.0.as_ref(), 0);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                // the pixels first, then the number
                gl.memory_barrier(glow::SHADER_STORAGE_BARRIER_BIT);
                glimpse.number.1 = glimpse.number.1 % 0x7FFF_FFFF + 1;
                gl.viewport(0, 0, 1, 1);
                gl.uniform_1_u32(glimpse.number.0.as_ref(), glimpse.number.1);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                gl.bind_buffer_base(glow::SHADER_STORAGE_BUFFER, 7, None);
                gl.memory_barrier(glow::CLIENT_MAPPED_BUFFER_BARRIER_BIT);
                gl.enable(glow::SCISSOR_TEST);
                glimpse.wait = Some(Wait::Number(glimpse.number.1));
            } else {
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
                gl.read_pixels(0, 0, columns as i32, rows as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::BufferOffset(0));
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
                glimpse.wait = gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0).ok().map(Wait::Fence);
            }
            gl.flush();
            self.times.reads += 1;
            self.times.read += at.elapsed();
        }
        true
    }

    /// what the last glimpse saw once the GPU is thru w/ it, rows from the top
    pub(crate) fn glimpsed(&mut self, columns: u32, rows: u32) -> Option<Vec<u8>> {
        let glimpse = self.glimpse.as_mut()?;
        let wait = glimpse.wait.as_ref()?;
        // SAFETY: the buffer holds as many bytes as are asked for
        unsafe {
            match (wait, glimpse.take) {
                (Wait::Number(number), Some((_, map))) => {
                    if std::ptr::read_volatile(map.add((columns * rows) as usize) as *const u32) != *number {
                        return None;
                    }
                    std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
                }
                (Wait::Fence(fence), _) => {
                    // GL_TIMEOUT_EXPIRED
                    if self.gl.client_wait_sync(*fence, glow::SYNC_FLUSH_COMMANDS_BIT, 0) == 0x911B {
                        return None;
                    }
                    self.gl.delete_sync(*fence);
                }
                _ => {}
            }
            let at = Instant::now();
            glimpse.wait = None;
            if let Some((_, map)) = glimpse.take {
                // out of the uncached memory in one go
                let mut packed = vec![0u16; (columns * rows) as usize];
                std::ptr::copy_nonoverlapping(map, packed.as_mut_ptr(), packed.len());
                let mut pixels = vec![255u8; packed.len() * 4];
                for (out, &c) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&packed) {
                    let (r, g, b) = ((c >> 11) as u8, (c >> 5 & 63) as u8, (c & 31) as u8);
                    *out = [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2, 255];
                }
                self.times.tile += at.elapsed();
                return Some(pixels);
            }
            let mut pixels = vec![0u8; (columns * rows * 4) as usize];
            self.gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(glimpse.buffer));
            self.gl.get_buffer_sub_data(glow::PIXEL_PACK_BUFFER, 0, &mut pixels);
            self.gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            pixels = pixels.chunks((columns * 4) as usize).rev().flatten().copied().collect();
            self.times.tile += at.elapsed();
            Some(pixels)
        }
    }

    /// what present would show, read back, for checking it
    pub(crate) fn presented(&mut self, addr: u32, stride: u32, columns: u32, rows: u32) -> Option<Vec<u8>> {
        self.presented_as(addr, stride, columns, columns, rows)
    }

    /// that many of the screen's columns in a picture that size
    pub(crate) fn drawn(&self) -> u32 {
        self.times.links
    }

    pub(crate) fn presented_as(&mut self, addr: u32, stride: u32, shown: u32, columns: u32, rows: u32) -> Option<Vec<u8>> {
        // SAFETY: a texture and framebuffer of our own, gone after
        unsafe {
            let texture = self.gl.create_texture().ok()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, columns as i32, rows as i32);
            let framebuffer = self.gl.create_framebuffer().ok()?;
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            self.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            let shown = self.present(addr, stride, shown, Some(framebuffer), [0, 0, columns as i32, rows as i32]);
            let mut pixels = vec![0u8; (columns * rows * 4) as usize];
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.get_tex_image(glow::TEXTURE_2D, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixels)));
            self.gl.delete_framebuffer(framebuffer);
            self.gl.delete_texture(texture);
            // the window's rows count from the bottom, the screen's from the top
            let row = (columns * 4) as usize;
            shown.then(|| pixels.chunks(row).rev().flatten().copied().collect())
        }
    }

    /// a texture w/ what a buffer drawn that many times its size holds, at its size
    fn shrunk(&mut self, whole: glow::Texture, kind: Kind, width: i32, height: i32, scale: i32) -> Result<glow::Texture, String> {
        // SAFETY: a texture of our own, the rectangles lie inside both
        unsafe {
            let small = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(small));
            self.gl.tex_storage_2d(glow::TEXTURE_2D, 1, kind.stored(), width, height);
            let (read, draw) = (self.alone(whole, kind)?, self.alone(small, kind)?);
            let gl = &self.gl;
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(read));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(draw));
            gl.disable(glow::SCISSOR_TEST);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            gl.stencil_mask(0xFF);
            let (what, filter) = match kind {
                Kind::Color(_) => (glow::COLOR_BUFFER_BIT, if scale == 1 { glow::NEAREST } else { glow::LINEAR }),
                Kind::Depth(2) => (glow::DEPTH_BUFFER_BIT, glow::NEAREST),
                Kind::Depth(_) => (glow::DEPTH_BUFFER_BIT | glow::STENCIL_BUFFER_BIT, glow::NEAREST),
            };
            gl.blit_framebuffer(0, 0, width * scale, height * scale, 0, 0, width, height, what, filter);
            gl.enable(glow::SCISSOR_TEST);
            Ok(small)
        }
    }

    /// what a buffer is drawn at from now on. What memory had in it comes along, a picture drawn there doesn't:
    /// the size only changes between two of them
    fn resize(&mut self, index: usize, scale: u32) -> Result<(), String> {
        let surface = &self.surfaces[index];
        let scale = scale.min(surface.room);
        if surface.scale == scale {
            return Ok(());
        }
        if surface.loaded {
            let (whole, kind, width, height, old) = (surface.texture, surface.kind, surface.width as i32, surface.height as i32, surface.scale as i32);
            let small = self.shrunk(whole, kind, width, height, old)?;
            let (read, draw) = (self.alone(small, kind)?, self.alone(whole, kind)?);
            let what = match kind {
                Kind::Color(_) => glow::COLOR_BUFFER_BIT,
                Kind::Depth(2) => glow::DEPTH_BUFFER_BIT,
                Kind::Depth(_) => glow::DEPTH_BUFFER_BIT | glow::STENCIL_BUFFER_BIT,
            };
            // SAFETY: the texture has room for it
            unsafe {
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(read));
                self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(draw));
                self.gl.disable(glow::SCISSOR_TEST);
                self.gl.blit_framebuffer(0, 0, width, height, 0, 0, width * scale as i32, height * scale as i32, what, glow::NEAREST);
                self.gl.enable(glow::SCISSOR_TEST);
                self.alone.remove(&small);
                self.gl.delete_framebuffer(read);
                self.gl.delete_texture(small);
            }
        }
        self.surfaces[index].scale = scale;
        Ok(())
    }

    fn write_back<M: GpuMemory>(&mut self, memory: &mut M, index: usize) {
        let surface = &self.surfaces[index];
        if !surface.dirty {
            return;
        }
        let (width, height, kind) = (surface.width, surface.height, surface.kind);
        let count = (width * height) as usize;
        let mut pixels = vec![0u8; count * if kind == Kind::Depth(2) { 2 } else { 4 }];
        let (format, data) = match kind {
            Kind::Color(_) => (glow::RGBA, glow::UNSIGNED_BYTE),
            Kind::Depth(2) => (glow::DEPTH_COMPONENT, glow::UNSIGNED_SHORT),
            Kind::Depth(_) => (glow::DEPTH_STENCIL, glow::UNSIGNED_INT_24_8),
        };
        let start = Instant::now();
        let (whole, big, room) = (surface.texture, surface.scale as i32, surface.room);
        // one w/ room for more is brought to its own size first
        let small = (room > 1).then(|| self.shrunk(whole, kind, width as i32, height as i32, big)).and_then(Result::ok);
        // SAFETY: the buffer is the size of the texture's one level in that format
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(small.unwrap_or(whole)));
            if small.is_some() || room == 1 {
            self.gl.get_tex_image(glow::TEXTURE_2D, 0, format, data, glow::PixelPackData::Slice(Some(&mut pixels)));
            }
            if let Some(small) = small {
                if let Some(framebuffer) = self.alone.remove(&small) {
                    self.gl.delete_framebuffer(framebuffer);
                }
                self.gl.delete_texture(small);
            }
        }
        let surface = &self.surfaces[index];
        self.times.reads += 1;
        self.times.read += start.elapsed();
        let start = Instant::now();
        let bpp = kind.bytes();
        let mut guest = vec![0u8; surface.len() as usize];
        for y in 0..height {
            for x in 0..width {
                let at = surface.offset(x, y);
                let out = &mut guest[at..at + bpp as usize];
                let from = (y * width + x) as usize;
                match kind {
                    Kind::Color(format) => format.encode([pixels[from * 4], pixels[from * 4 + 1], pixels[from * 4 + 2], pixels[from * 4 + 3]], out),
                    Kind::Depth(2) => out.copy_from_slice(&pixels[from * 2..from * 2 + 2]),
                    Kind::Depth(bytes) => {
                        let word = u32::from_le_bytes([pixels[from * 4], pixels[from * 4 + 1], pixels[from * 4 + 2], pixels[from * 4 + 3]]);
                        out[..3].copy_from_slice(&(word >> 8).to_le_bytes()[..3]);
                        if bytes == 4 {
                            out[3] = word as u8;
                        }
                    }
                }
            }
        }
        memory.write(surface.addr, &guest);
        self.times.tile += start.elapsed();
        self.surfaces[index].dirty = false;
    }

    fn load<M: GpuMemory>(&mut self, memory: &mut M, index: usize) {
        let start = Instant::now();
        let surface = &self.surfaces[index];
        let (width, height, kind, bpp) = (surface.width, surface.height, surface.kind, surface.kind.bytes());
        let mut guest = vec![0u8; surface.len() as usize];
        memory.read(surface.addr, &mut guest);
        let step = if kind == Kind::Depth(2) { 2 } else { 4 };
        let mut pixels = vec![0u8; (width * height) as usize * step];
        for y in 0..height {
            for x in 0..width {
                let at = surface.offset(x, y);
                let from = &guest[at..at + bpp as usize];
                let to = (y * width + x) as usize * step;
                let out = &mut pixels[to..to + step];
                match kind {
                    Kind::Color(format) => out.copy_from_slice(&format.decode(from)),
                    Kind::Depth(2) => out.copy_from_slice(from),
                    Kind::Depth(bytes) => {
                        let depth = u32::from_le_bytes([from[0], from[1], from[2], 0]);
                        let stencil = if bytes == 4 { u32::from(from[3]) } else { 0 };
                        out.copy_from_slice(&((depth << 8) | stencil).to_le_bytes());
                    }
                }
            }
        }
        let (format, data) = match kind {
            Kind::Color(_) => (glow::RGBA, glow::UNSIGNED_BYTE),
            Kind::Depth(2) => (glow::DEPTH_COMPONENT, glow::UNSIGNED_SHORT),
            Kind::Depth(_) => (glow::DEPTH_STENCIL, glow::UNSIGNED_INT_24_8),
        };
        // SAFETY: the pixels are the size of the texture
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(surface.texture));
            self.gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, width as i32, height as i32, format, data, glow::PixelUnpackData::Slice(Some(&pixels)));
        }
        self.surfaces[index].valid = true;
        (self.surfaces[index].scale, self.surfaces[index].loaded) = (1, true);
        self.surfaces[index].version += 1;
        self.times.loads += 1;
        self.times.load += start.elapsed();
    }

    /// the texture for a buffer, loaded w/ what memory holds unless the GPU's copy is current
    fn surface<M: GpuMemory>(&mut self, memory: &mut M, addr: u32, width: u32, height: u32, kind: Kind, linear: bool, load: bool) -> Result<usize, String> {
        let len = width * height * kind.bytes();
        let found = self.surfaces.iter().position(|s| s.addr == addr && s.width == width && s.height == height && s.kind == kind && s.linear == linear);
        // anything else lying there goes back to memory first
        for index in 0..self.surfaces.len() {
            if Some(index) != found && self.surfaces[index].overlaps(addr, len) {
                let other = &self.surfaces[index];
                // one about to be written over whole needn't come back first
                if !load && addr <= other.addr && u64::from(addr) + u64::from(len) >= u64::from(other.addr) + u64::from(other.len()) {
                    self.surfaces[index].dirty = false;
                } else {
                    self.write_back(memory, index);
                }
                self.surfaces[index].valid = false;
            }
        }
        let index = match found {
            Some(index) => index,
            None => {
                // the top screen's
                let room = if width >= 240 && height >= 400 { MOST_SCALE } else { 1 };
                // SAFETY: plain object creation
                let texture = unsafe {
                    let texture = self.gl.create_texture()?;
                    self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                    self.gl.tex_storage_2d(glow::TEXTURE_2D, 1, kind.stored(), (width * room) as i32, (height * room) as i32);
                    texture
                };
                self.surfaces.push(Surface { addr, width, height, kind, linear, texture, room, scale: 1, loaded: false, dirty: false, valid: false, version: 0 });
                self.surfaces.len() - 1
            }
        };
        if load && !self.surfaces[index].valid {
            self.load(memory, index);
        }
        Ok(index)
    }

    /// a texture's texture made again bigger, none when it isn't to be
    fn honed(&mut self, small: glow::Texture, width: u32, height: u32, wraps: [bool; 2]) -> Option<(glow::Texture, u32)> {
        let times = match width * height {
            0..=0x1_0000 => 4,
            0x1_0001..=0x4_0000 => 2,
            _ => return None,
        };
        let bytes = width * height * times * times * 4 / 3 * 4;
        let (program, how) = self.hone?;
        if self.honed_bytes + bytes > MOST_HONED {
            return None;
        }
        self.strayed = true;
        // SAFETY: objects of our own, the framebuffer goes right after
        unsafe {
            let gl = &self.gl;
            let big = gl.create_texture().ok()?;
            let levels = times.ilog2() as i32 + 1;
            gl.bind_texture(glow::TEXTURE_2D, Some(big));
            gl.tex_storage_2d(glow::TEXTURE_2D, levels, glow::RGBA8, (width * times) as i32, (height * times) as i32);
            let framebuffer = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(big), 0);
            for state in [glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::BLEND, glow::COLOR_LOGIC_OP, glow::CULL_FACE] {
                gl.disable(state);
            }
            gl.color_mask(true, true, true, true);
            gl.viewport(0, 0, (width * times) as i32, (height * times) as i32);
            gl.use_program(Some(program));
            gl.uniform_4_i32(how.as_ref(), wraps[0] as i32, wraps[1] as i32, times as i32, 0);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(small));
            gl.bind_sampler(0, None);
            gl.bind_vertex_array(Some(self.upright.1));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(framebuffer);
            gl.bind_texture(glow::TEXTURE_2D, Some(big));
            gl.generate_mipmap(glow::TEXTURE_2D);
            self.honed_bytes += bytes;
            self.times.honed += 1;
            Some((big, bytes))
        }
    }

    /// `hone` for one to be made again bigger, w/ which ways it repeats
    fn texture(&mut self, texels: &Arc<[[u8; 4]]>, width: u32, height: u32, levels: u32, hone: Option<[bool; 2]>) -> Result<glow::Texture, String> {
        // (they start on even addresses)
        let key = Arc::as_ptr(texels) as *const u8 as usize | hone.is_some() as usize;
        if let Some(found) = self.textures.get_mut(&key) {
            found.2 = self.draws;
            return Ok(found.0);
        }
        if self.textures.len() >= MOST_TEXTURES {
            let old = self.draws.saturating_sub(MOST_TEXTURES as u64);
            let gl = &self.gl;
            let honed = &mut self.honed_bytes;
            self.textures.retain(|_, (texture, _, used, bytes)| {
                let keep = *used > old;
                if !keep {
                    // SAFETY: nothing draws w/ it any more
                    unsafe { gl.delete_texture(*texture) };
                    *honed -= *bytes;
                }
                keep
            });
        }
        let start = Instant::now();
        // SAFETY: each size's texels follow the last's, as many as the size has
        let texture = unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_storage_2d(glow::TEXTURE_2D, levels as i32, glow::RGBA8, width as i32, height as i32);
            let mut start = 0;
            for level in 0..levels {
                let (width, height) = (width >> level, height >> level);
                let count = (width * height) as usize;
                let pixels = bytes_of(&texels[start..start + count]);
                self.gl.tex_sub_image_2d(glow::TEXTURE_2D, level as i32, 0, 0, width as i32, height as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(pixels)));
                start += count;
            }
            texture
        };
        let mut kept = (texture, 0);
        if let Some(wraps) = hone {
            if let Some(big) = self.honed(texture, width, height, wraps) {
                // SAFETY: only what was just drawn read it
                unsafe { self.gl.delete_texture(texture) };
                kept = big;
            }
        }
        let texture = kept.0;
        self.textures.insert(key, (texture, texels.clone(), self.draws, kept.1));
        self.times.textures += 1;
        self.times.texture += start.elapsed();
        Ok(texture)
    }

    fn sampler(&mut self, key: [i32; 8]) -> Result<glow::Sampler, String> {
        if let Some(&sampler) = self.samplers.get(&key) {
            return Ok(sampler);
        }
        let [magnify, minify, between, s, t, low, high, bias] = key;
        let minify = match (minify != 0, between != 0) {
            (false, false) => glow::NEAREST_MIPMAP_NEAREST,
            (false, true) => glow::NEAREST_MIPMAP_LINEAR,
            (true, false) => glow::LINEAR_MIPMAP_NEAREST,
            (true, true) => glow::LINEAR_MIPMAP_LINEAR,
        };
        // SAFETY: plain object creation
        let sampler = unsafe {
            let sampler = self.gl.create_sampler()?;
            self.gl.sampler_parameter_i32(sampler, glow::TEXTURE_MAG_FILTER, if magnify != 0 { glow::LINEAR } else { glow::NEAREST } as i32);
            self.gl.sampler_parameter_i32(sampler, glow::TEXTURE_MIN_FILTER, minify as i32);
            self.gl.sampler_parameter_i32(sampler, glow::TEXTURE_WRAP_S, s);
            self.gl.sampler_parameter_i32(sampler, glow::TEXTURE_WRAP_T, t);
            self.gl.sampler_parameter_f32(sampler, glow::TEXTURE_MIN_LOD, low as f32);
            self.gl.sampler_parameter_f32(sampler, glow::TEXTURE_MAX_LOD, high as f32);
            self.gl.sampler_parameter_f32(sampler, glow::TEXTURE_LOD_BIAS, bias as f32 / 256.0);
            sampler
        };
        self.samplers.insert(key, sampler);
        Ok(sampler)
    }

    /// a draw nobody will see, left out b4 anything gets read for it
    pub(super) fn unseen(&mut self, target: u32) -> bool {
        let unseen = self.eyes.unseen(target);
        self.times.unseen += unseen as u32;
        unseen
    }

    /// whether vertices get shaded on the GPU
    pub(super) fn shades(&self) -> bool {
        self.shades
    }

    /// does it take the title's arrays as they are
    pub(super) fn takes_raw(&self) -> bool {
        self.shades && self.ring.is_some() && !self.decodes
    }

    /// the vertex array that reads attributes that way
    fn array_for(&mut self, format: Format) -> Result<glow::VertexArray, String> {
        if let Some(&array) = self.formats.get(&format) {
            return Ok(array);
        }
        // SAFETY: plain object creation
        let array = unsafe {
            let array = self.gl.create_vertex_array()?;
            self.gl.bind_vertex_array(Some(array));
            for (register, &field) in format.iter().enumerate().filter(|(_, &field)| field != 0) {
                let ty = [glow::BYTE, glow::UNSIGNED_BYTE, glow::SHORT, glow::FLOAT][(field >> 20 & 3) as usize];
                self.gl.enable_vertex_attrib_array(register as u32);
                self.gl.vertex_attrib_format_f32(register as u32, (field >> 16 & 7) as i32, ty, false, field & 0xFFFF);
                self.gl.vertex_attrib_binding(register as u32, field >> 24 & 0xF);
            }
            array
        };
        self.formats.insert(format, array);
        Ok(array)
    }

    /// the program translated and compiled, none when it has to stay on the CPU
    fn vertex_program(&mut self, shading: &Shading) -> Option<glow::Program> {
        let key: VertexKey = (shading.unit.fingerprint(), shading.unit.entry_point, shading.semantics);
        if let Some(&program) = self.vertex_programs.get(&key) {
            return program;
        }
        let start = Instant::now();
        self.times.links += 1;
        let made = shading
            .unit
            .prepared()
            .ok_or_else(|| "the program was not prepared".to_owned())
            .and_then(|program| glsl::translate(&program, key.1, &key.2))
            .and_then(|translated| {
                let text = vertex_source(&translated);
                // SAFETY: the context is current
                unsafe { separate(&self.gl, &self.pipelines, glow::VERTEX_SHADER, &text) }.map(|program| (program, text))
            });
        self.times.link += start.elapsed();
        if let Some(kept) = self.pipelines.kept.borrow_mut().as_mut() {
            kept.save();
        }
        log::info!("shader de vertices da entrada {} compilado em {:.1?}", key.1, start.elapsed());
        let program = match made {
            Ok((program, text)) => {
                if let Some(path) = &self.cache {
                    let mut record = Vec::with_capacity(VERTEX_RECORD + text.len());
                    record.extend(key.0.to_le_bytes());
                    record.extend(key.1.to_le_bytes());
                    record.extend(key.2.iter().flat_map(|word| word.to_le_bytes()));
                    record.extend((text.len() as u32).to_le_bytes());
                    record.extend(text.as_bytes());
                    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path.with_extension("vs")) {
                        let _ = std::io::Write::write_all(&mut file, &record);
                    }
                }
                Some(program)
            }
            Err(error) => {
                log::error!("a vertex shader stays on the CPU, {error}");
                None
            }
        };
        self.vertex_programs.insert(key, program);
        program
    }

    pub(super) fn draw<M: GpuMemory>(
        &mut self,
        memory: &mut M,
        r: &[u32],
        state: &DrawState,
        geometry: Geometry,
    ) -> Result<bool, String> {
        let target = &state.target;
        let (width, height) = (target.buffer_width, target.buffer_height);
        let (left, bottom) = (target.left.max(0), target.bottom.max(0));
        let (right, top) = (target.right.min(width as i32), target.top.min(height as i32));
        let count = match &geometry {
            Geometry::Placed { triangles, .. } => triangles.len(),
            Geometry::Shaded(shading) => shading.elements.count(),
        };
        if count == 0 || left >= right || bottom >= top {
            return Ok(true);
        }
        if width % 8 != 0 || height % 8 != 0 {
            return Err(format!("a {width}x{height} buffer isn't whole tiles"));
        }
        if self.eyes.unseen(target.addr) {
            return Ok(true);
        }
        self.draws += 1;
        self.clocks.begin(&self.gl, SCENE);
        let started = Instant::now();

        let depth_map = state.depth_map;
        let vertex = match &geometry {
            Geometry::Placed { .. } => self.placed_vertex,
            Geometry::Shaded(shading) => match self.vertex_program(shading) {
                Some(program) => program,
                None => return Ok(false),
            },
        };
        self.drawn[matches!(geometry, Geometry::Placed { .. }) as usize] += 1;

        // what paints
        // the depth map goes thru the viewport where it fits, what the CPU placed carries its depth in its position
        let mapped = (depth_map.offset, depth_map.offset - depth_map.scale);
        let shaded = matches!(geometry, Geometry::Shaded(_));
        // one that only hangs over an end a little (titles do that to keep decals off what they lie on) is a range that
        // fits, moved by the rasterizer. A shader that writes depth has the GPU shade all that's hidden first
        let offset = self.offsets[state.depth_stencil.as_ref().is_some_and(|d| d.bytes == 2) as usize];
        let (mapped, moved) = match (mapped.0.min(mapped.1), mapped.0.max(mapped.1)) {
            _ if !shaded || depth_map.w_buffer || offset.is_none() => (mapped, 0.0),
            (low, high) if low < 0.0 && high - low <= 1.0 => ((mapped.0 - low, mapped.1 - low), low),
            (low, high) if high > 1.0 && high - low <= 1.0 => ((mapped.0 - (high - 1.0), mapped.1 - (high - 1.0)), high - 1.0),
            _ => (mapped, 0.0),
        };
        let mapped = if moved != 0.0 { (mapped.0.clamp(0.0, 1.0), mapped.1.clamp(0.0, 1.0)) } else { mapped };
        let writes_depth = depth_map.w_buffer || shaded && ![mapped.0, mapped.1].iter().all(|d| (0.0..=1.0).contains(d));
        let mut enabled = 0;
        for (unit, bound) in state.textures.iter().enumerate() {
            enabled |= (bound.is_some() as u32) << unit;
        }
        let texture_config = (r[REG_TEXTURE_CONFIG] & !7) | enabled;
        let depth_flags = depth_map.w_buffer as u32 | ((shaded && writes_depth) as u32) << 1;
        // the uniform block, laid out as raster.frag's Draw
        let mut words = std::mem::take(&mut self.uniform_words);
        words.clear();
        for base in STAGE_REGISTERS {
            words.extend([r[base], r[base + 1], r[base + 2], r[base + 3], r[base + 4], 0, 0, 0]);
        }
        words.extend([r[REG_UPDATE_BUFFER], r[REG_BUFFER_COLOR], r[REG_ALPHA_TEST], texture_config]);
        for base in crate::raster::TEXTURE_UNIT_BASES {
            words.extend([r[base + 2], r[base], 0, 0]);
        }
        words.extend([depth_flags, state.lighting.is_some() as u32, depth_map.scale.to_bits(), depth_map.offset.to_bits()]);
        match state.lighting {
            Some(lighting) => lighting.pack(&mut words),
            None => words.resize(UNIFORM_WORDS - PROCTEX_WORDS - FOG_WORDS, 0),
        }
        for offset in 0..6 {
            words.push(r[proctex::REG_CONFIG + offset]);
        }
        words.extend([0, 0]);
        words.extend([r[fog::REG_COLOR], 0, 0, 0]);

        let mut fragment = [0u32; FRAGMENT_CONSTANTS];
        for (i, base) in STAGE_REGISTERS.into_iter().enumerate() {
            fragment[i] = r[base] & 0x0FFF_0FFF;
            fragment[6 + i] = r[base + 1] & 0x0077_7FFF;
            fragment[12 + i] = r[base + 2] & 0x000F_000F;
            fragment[18 + i] = r[base + 4] & 0x0003_0003;
        }
        fragment[24] = r[REG_UPDATE_BUFFER] & 0xFF00;
        fragment[25] = texture_config & 0x2707;
        fragment[26] = state.lighting.is_some() as u32;
        // a test that's off or always passes is none
        fragment[27] = r[REG_ALPHA_TEST] & 0x71;
        if fragment[27] & 1 == 0 || fragment[27] >> 4 == 1 {
            fragment[27] = 0;
        }
        fragment[28] = depth_flags | ((writes_depth as u32) * 4);
        setup_rest(&mut fragment, &words);
        if self.probe.is_none() && !self.programs.contains_key(&fragment) && !self.pending.contains(&fragment) {
            if let Some(path) = &self.cache {
                let record: Vec<u8> = fragment.iter().flat_map(|word| word.to_le_bytes()).collect();
                append(path.clone(), record);
            }
        }
        let gl = &self.gl;
        let pipelines = &self.pipelines;
        let times = &mut self.times;
        let probe = self.probe.map(|programs| programs[(fragment[25] & 1) as usize]);
        self.counts.of(&fragment);
        let program = if probe.is_some() { probe } else { *self.programs.entry(fragment).or_insert_with(|| {
            let start = Instant::now();
            times.links += 1;
            self.compiled += 1;
            // SAFETY: the context is current
            let mut learned = Vec::new();
            let made = unsafe { fragment_program(gl, pipelines, &fragment, &mut learned) };
            learn(pipelines, &learned);
            if let Some(kept) = pipelines.kept.borrow_mut().as_mut() {
                kept.save();
            }
            times.link += start.elapsed();
            match made {
                Ok(program) => Some(program),
                Err(error) => {
                    log::error!("a fragment shader failed, {error}");
                    None
                }
            }
        }) };
        let Some(program) = program else { return Ok(true) };

        // what was drawn b4 and is a texture now, copied b4 the target may push it out
        let mut drawn = [None; 3];
        for (unit, bound) in state.textures.iter().enumerate() {
            if let Some(wanted) = bound.as_ref().and_then(|bound| bound.drawn) {
                drawn[unit] = Some(self.copied(&wanted)?);
            }
        }

        // the buffers
        let color = self.surface(memory, target.addr, width, height, Kind::Color(target.format), false, true)?;
        let depth = match &state.depth_stencil {
            Some(d) => Some(self.surface(memory, d.addr, width, height, Kind::Depth(d.bytes), false, true)?),
            None => None,
        };
        // loading one may have pushed the other out
        if !self.surfaces[color].valid {
            self.load(memory, color);
        }
        let scale = if self.eyes.bottom == Some(target.addr) { 1 } else { self.scale };
        for index in [Some(color), depth].into_iter().flatten() {
            self.resize(index, scale)?;
        }
        let big = self.surfaces[color].scale as i32;
        let color_texture = self.surfaces[color].texture;
        let depth_texture = depth.map(|d| self.surfaces[d].texture);
        if big > 1 {
            self.counts.enlarged(color_texture.0.get(), depth_texture.map_or(0, |texture| texture.0.get()));
        }
        let framebuffer = match self.framebuffers.get(&(color_texture, depth_texture)) {
            Some(&framebuffer) => framebuffer,
            // SAFETY: both textures are the draw's size
            None => unsafe {
                let framebuffer = self.gl.create_framebuffer()?;
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
                self.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(color_texture), 0);
                if let Some(texture) = depth_texture {
                    let stencil = self.surfaces[depth.unwrap_or(0)].kind != Kind::Depth(2);
                    let attachment = if stencil { glow::DEPTH_STENCIL_ATTACHMENT } else { glow::DEPTH_ATTACHMENT };
                    self.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, attachment, glow::TEXTURE_2D, Some(texture), 0);
                }
                let status = self.gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    return Err(format!("incomplete framebuffer 0x{status:x}"));
                }
                self.framebuffers.insert((color_texture, depth_texture), framebuffer);
                framebuffer
            },
        };

        // the textures
        let mut units = [(self.blank, None); 3];
        // what's laid flat over the top screen: letters, icons and boxes
        let flat = scale > 1 && self.surfaces[color].room > 1 && state.lighting.is_none() && state.depth_stencil.as_ref().is_none_or(|d| d.test.is_none());
        for (unit, bound) in state.textures.iter().enumerate() {
            let Some(bound) = bound else { continue };
            let hone = (flat && bound.levels <= 1 && drawn[unit].is_none() && bound.linear).then(|| [bound.wrap_s, bound.wrap_t].map(|wrap| matches!(wrap, super::Wrap::Repeat)));
            let texture = match drawn[unit] {
                Some(texture) => texture,
                None if bound.texels.is_empty() => continue,
                None => self.texture(&bound.texels, bound.width, bound.height, bound.levels.max(1), hone)?,
            };
            let wrap = |wrap: super::Wrap| match wrap {
                super::Wrap::Repeat => glow::REPEAT as i32,
                super::Wrap::MirroredRepeat => glow::MIRRORED_REPEAT as i32,
                _ => glow::CLAMP_TO_EDGE as i32,
            };
            let lod = bound.lod;
            let (minify, between, low, high, bias) = match bound.levels {
                // (one made again has a size for each it may be shown at)
                0 | 1 if hone.is_some() => (true, false, 0, 2, 0),
                0 | 1 => (bound.linear, false, 0, 0, 0),
                _ => (lod.linear, lod.between, i32::from(lod.min), i32::from(lod.max), i32::from(lod.bias)),
            };
            let key = [bound.linear as i32, minify as i32, between as i32, wrap(bound.wrap_s), wrap(bound.wrap_t), low, high, bias];
            units[unit] = (texture, Some(self.sampler(key)?));
        }

        // the date's plate: its own picture, then nothing but what's written on it, all at once. Anything else ends it
        let mut bounds = state.textures.iter().flatten();
        let (only, more) = (bounds.next(), bounds.next().is_some());
        match only.filter(|_| flat && !more) {
            Some(bound) if (bound.width, bound.height) == (128, 64) => {
                if !self.plate.as_ref().is_some_and(|(known, _)| Arc::ptr_eq(known, &bound.texels)) {
                    let mark = bound.texels.as_flattened().iter().fold(0xcbf2_9ce4_8422_2325u64, |mark, &byte| (mark ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
                    self.plate = Some((bound.texels.clone(), mark == PLATE));
                }
                self.plate_left = if self.plate.as_ref().is_some_and(|plate| plate.1) { PLATE_DRAWS } else { 0 };
            }
            Some(bound) if (bound.width, bound.height) == (128, 128) => self.plate_left = self.plate_left.saturating_sub(1),
            _ => self.plate_left = 0,
        }
        let smaller = if self.plate_left > 0 { f32::from_bits(CLOCK.load(std::sync::atomic::Ordering::Relaxed)) } else { 1.0 };

        let held = (state.tables.id(), state.tables.generation(), state.proctex_tables.generation(), state.fog_table.generation());
        if self.tables_held != Some(held) {
            let mut mark = [0u64; 2];
            for ((seen, table), &changed) in self.tables_marks.iter_mut().zip(state.tables.entries()).zip(state.tables.changed()) {
                if (seen.0, seen.1) != (held.0, changed) {
                    *seen = (held.0, changed, table_mark(table));
                }
                mark = marked(mark, seen.2);
            }
            let key = (mark, held.2, held.3);
            let known = self.tables_kept.get_mut(&key).map(|kept| {
                kept.1 = self.draws;
                kept.0
            });
            self.tables = match known {
                Some(buffer) => buffer,
                None => {
                    if self.tables_kept.len() >= MOST_TABLES {
                        if let Some((&oldest, &(buffer, _))) = self.tables_kept.iter().min_by_key(|(_, kept)| kept.1) {
                            self.tables_kept.remove(&oldest);
                            // SAFETY: the next draw binds another one
                            unsafe { self.gl.delete_buffer(buffer) };
                        }
                    }
                    self.times.tables += 1;
            let mut floats: Vec<f32> = Vec::with_capacity(TABLES_FLOATS);
            floats.extend(state.tables.entries().iter().flat_map(|table| table.as_flattened()));
            floats.extend(state.proctex_tables.maps().as_flattened().as_flattened());
            let (colors, steps) = state.proctex_tables.colors();
            floats.extend(colors.as_flattened());
            floats.extend(steps.as_flattened());
            floats.extend(state.fog_table.entries().as_flattened());
                    // SAFETY: a plain upload
                    let buffer = unsafe {
                        let buffer = self.gl.create_buffer()?;
                        self.gl.bind_buffer(glow::SHADER_STORAGE_BUFFER, Some(buffer));
                        self.gl.buffer_data_u8_slice(glow::SHADER_STORAGE_BUFFER, bytes_of(&floats), glow::STATIC_DRAW);
                        buffer
                    };
                    self.tables_kept.insert(key, (buffer, self.draws));
                    buffer
                }
            };
            self.tables_held = Some(held);
        }

        // how the shaded draw's vertices lie, and the ones the CPU decoded
        let mut decoded_stride = 0;
        let (mut floats, mut shading_data) = (std::mem::take(&mut self.floats), std::mem::take(&mut self.shading_data));
        let array = match &geometry {
            Geometry::Placed { .. } => self.vertex_array,
            Geometry::Shaded(shading) => {
                shading_words(&mut shading_data, shading, depth_map);
                if let Some(own) = self.flat.sky(&shading.unit.float_uniforms[..]) {
                    for (word, value) in shading_data[25 * 4..28 * 4].iter_mut().zip(own.as_flattened()) {
                        *word = value.to_bits();
                    }
                }
                if let Some(words) = self.flat.of(&shading.unit.float_uniforms[..]) {
                    shading_data[ATTRIBUTES_AT..ATTRIBUTES_AT + 32].copy_from_slice(words);
                    shading_data[FLAT_SWITCH] = self.flat.open(&shading.unit.float_uniforms[..]);
                }
                let format = match shading.inputs {
                    Inputs::Raw(raw) => raw_format(shading.unit, raw),
                    Inputs::Decoded(vertices) => {
                        let (format, stride) = decoded(shading.unit, vertices, &mut floats);
                        decoded_stride = stride;
                        format
                    }
                };
                self.array_for(format)?
            }
        };

        // SAFETY: every object is bound right b4 its use, the indices lie inside the vertices
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.scissor(left * big, bottom * big, (right - left) * big, (top - bottom) * big);
            // a program in use goes b4 any pipeline
            if std::mem::take(&mut self.strayed) {
                gl.use_program(None);
            }
            // a pair keeps its pipeline: changing one's stages has the driver check them again
            let pipelines = &self.pipelines;
            let pair = *self.pairs.entry((vertex.0.get(), program.0.get())).or_insert_with(|| {
                let mut pair = 0u32;
                (pipelines.generate)(1, &mut pair);
                // GL_VERTEX_SHADER_BIT and GL_FRAGMENT_SHADER_BIT
                (pipelines.stages)(pair, 1, vertex.0.get());
                (pipelines.stages)(pair, 2, program.0.get());
                pair
            });
            (self.pipelines.bind)(pair);
            for (unit, (texture, sampler)) in units.into_iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.bind_sampler(unit as u32, sampler);
            }
            gl.active_texture(glow::TEXTURE0);
            let at = Instant::now();
            // where the shaded draw's pieces went: the block, the program's uniforms and the indices; the arrays get bound
            // to the draw's vertex array at once
            gl.bind_vertex_array(Some(array));
            let mut placed_in_ring = None;
            if let (Some(ring), Geometry::Shaded(shading)) = (&mut self.ring, &geometry) {
                let arrays: usize = match shading.inputs {
                    Inputs::Raw(raw) => raw.arrays.iter().map(|&(_, length, _)| aligned(length as usize)).sum(),
                    Inputs::Decoded(_) => aligned(floats.len() * 4),
                };
                let indices = match shading.elements {
                    Elements::Triangles(indices) => aligned(indices.len() * 4),
                    Elements::Raw { indices, .. } => indices.map_or(0, |(bytes, _)| aligned(bytes.len())),
                };
                if ring.reserve(gl, aligned(words.len() * 4) + aligned(shading_data.len() * 4) + arrays + indices) {
                    let block = self.last_block.put(ring, &words);
                    let uniforms = self.last_shading.put(ring, &shading_data);
                    match shading.inputs {
                        Inputs::Raw(raw) => {
                            for (binding, &(addr, length, stride)) in raw.arrays.iter().enumerate() {
                                let Some(bytes) = memory.slice(addr, length as usize) else { return Ok(false) };
                                let (at, _) = ring.push(bytes);
                                gl.bind_vertex_buffer(binding as u32, Some(ring.buffer), at, stride as i32);
                            }
                            gl.bind_vertex_buffer(DEFAULTS_BINDING, Some(ring.buffer), uniforms.0 + DEFAULTS_AT as i32 * 4, 0);
                        }
                        Inputs::Decoded(_) => {
                            let (at, _) = ring.push(bytes_of(&floats));
                            gl.bind_vertex_buffer(0, Some(ring.buffer), at, decoded_stride);
                        }
                    }
                    let indices = match shading.elements {
                        Elements::Triangles(indices) => ring.push(bytes_of(indices)),
                        Elements::Raw { indices: None, .. } => (0, 0),
                        Elements::Raw { indices: Some((bytes, _)), first: 0, .. } => ring.push(bytes),
                        Elements::Raw { indices: Some((bytes, short)), first, .. } => {
                            let moved = &mut self.moved;
                            moved.clear();
                            if short {
                                moved.extend(bytes.as_chunks::<2>().0.iter().flat_map(|b| (u16::from_le_bytes(*b) - first as u16).to_le_bytes()));
                            } else {
                                moved.extend(bytes.iter().map(|&index| index - first as u8));
                            }
                            ring.push(moved)
                        }
                    };
                    placed_in_ring = Some((ring.buffer, [block, uniforms, indices]));
                } else if matches!(shading.inputs, Inputs::Raw(_)) {
                    return Ok(false);
                }
            }
            match placed_in_ring {
                Some((buffer, [block, ..])) => gl.bind_buffer_range(glow::UNIFORM_BUFFER, 3, Some(buffer), block.0, block.1),
                None => {
                    gl.bind_buffer(glow::UNIFORM_BUFFER, Some(self.uniforms));
                    gl.buffer_data_u8_slice(glow::UNIFORM_BUFFER, bytes_of(&words), glow::STREAM_DRAW);
                    gl.bind_buffer_base(glow::UNIFORM_BUFFER, 3, Some(self.uniforms));
                }
            }
            self.times.data += at.elapsed();
            gl.bind_buffer_base(glow::SHADER_STORAGE_BUFFER, 4, Some(self.tables));

            let [red, green, blue, alpha] = target.write;
            gl.color_mask(red, green, blue, alpha);
            let writable = r[REG_DEPTH_STENCIL_WRITE] != 0;
            let (test, write) = state.depth_stencil.as_ref().map_or((None, false), |d| (d.test, d.write_depth));
            // w/ the test off the PICA still writes depth, GL only does that while testing
            if test.is_some() || write {
                gl.enable(glow::DEPTH_TEST);
                gl.depth_func(test.map_or(glow::ALWAYS, compare));
            } else {
                gl.disable(glow::DEPTH_TEST);
            }
            gl.depth_mask(write);
            let stencil = state.depth_stencil.as_ref().filter(|d| d.bytes == 4).and_then(|_| Stencil::read(r, writable));
            match &stencil {
                Some(s) => {
                    gl.enable(glow::STENCIL_TEST);
                    gl.stencil_func(compare(s.function), i32::from(s.reference), u32::from(s.compare_mask));
                    gl.stencil_mask(if writable { u32::from(s.write_mask) } else { 0 });
                    gl.stencil_op(stencil_op(s.fail), stencil_op(s.depth_fail), stencil_op(s.pass));
                }
                None => gl.disable(glow::STENCIL_TEST),
            }
            // one times the new color and none of the old, added: the same w/o reading the old
            let replaces = r[REG_BLEND_FUNC] & 0xFFFF_0707 == 0x0101_0000;
            if r[REG_COLOR_OPERATION] & 0x100 != 0 && !replaces {
                let config = r[REG_BLEND_FUNC];
                let [cr, cg, cb, ca] = r[REG_BLEND_COLOR].to_le_bytes().map(|c| f32::from(c) / 255.0);
                gl.enable(glow::BLEND);
                gl.blend_color(cr, cg, cb, ca);
                gl.blend_equation_separate(equation(config), equation(config >> 8));
                gl.blend_func_separate(factor(config >> 16), factor(config >> 20), factor(config >> 24), factor(config >> 28));
            } else {
                gl.disable(glow::BLEND);
            }
            match state.logic_op {
                Some(op) if r[REG_COLOR_OPERATION] & 0x100 == 0 => {
                    gl.enable(glow::COLOR_LOGIC_OP);
                    (self.set_logic_op)(logic_op(op));
                }
                _ => gl.disable(glow::COLOR_LOGIC_OP),
            }

            if placed_in_ring.is_none() {
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.indices));
            }
            match &geometry {
                Geometry::Placed { vertices: placed, triangles } => {
                gl.viewport(0, 0, width as i32 * big, height as i32 * big);
                gl.enable(glow::DEPTH_CLAMP);
                gl.disable(glow::CLIP_DISTANCE0);
                gl.disable(glow::CULL_FACE);
                gl.depth_range_f32(0.0, 1.0);
                let mut vertices: Vec<f32> = Vec::with_capacity(placed.len() * 24);
                for v in placed.iter() {
                    let w = 1.0 / v.inv_w;
                    let x = v.x / width as f32 * 2.0 - 1.0;
                    let y = v.y / height as f32 * 2.0 - 1.0;
                    let z = v.z * depth_map.scale + depth_map.offset;
                    let (c, t, q, view) = (v.color_over_w, v.texcoords_over_w, v.quaternion_over_w, v.view_over_w);
                    vertices.extend([
                        x * w, y * w, 0.0, w,
                        c[0] * w, c[1] * w, c[2] * w, c[3] * w,
                        t[0][0] * w, t[0][1] * w, t[1][0] * w, t[1][1] * w,
                        t[2][0] * w, t[2][1] * w, z, 0.0,
                        q[0] * w, q[1] * w, q[2] * w, q[3] * w,
                        view[0] * w, view[1] * w, view[2] * w, v.texcoord0_w_over_w * w,
                    ]);
                }
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(&vertices), glow::STREAM_DRAW);
                    gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes_of(triangles), glow::STREAM_DRAW);
                    gl.draw_elements(glow::TRIANGLES, triangles.len() as i32, glow::UNSIGNED_INT, 0);
                }
                Geometry::Shaded(shading) => {
                    let at = Instant::now();
                    let indices = match placed_in_ring {
                        Some((buffer, [_, uniforms, indices])) => {
                            gl.bind_buffer_range(glow::SHADER_STORAGE_BUFFER, 6, Some(buffer), uniforms.0, uniforms.1);
                            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffer));
                            indices.0
                        }
                        None => {
                            let Elements::Triangles(triangles) = shading.elements else { return Ok(false) };
                            gl.bind_buffer(glow::SHADER_STORAGE_BUFFER, Some(self.shading));
                            gl.buffer_data_u8_slice(glow::SHADER_STORAGE_BUFFER, bytes_of(&shading_data), glow::STREAM_DRAW);
                            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.shader_inputs));
                            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(&floats), glow::STREAM_DRAW);
                            gl.bind_buffer_base(glow::SHADER_STORAGE_BUFFER, 6, Some(self.shading));
                            gl.bind_vertex_buffer(0, Some(self.shader_inputs), 0, decoded_stride);
                            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes_of(triangles), glow::STREAM_DRAW);
                            0
                        }
                    };
                    self.times.data += at.elapsed();
                    // (towards the screen's lower left corner, which the buffer holds first across and last down)
                    let (x, y, w, h) = shading.viewport;
                    let (x, y, w, h) = (x * smaller, y * smaller + (y + h) * (1.0 - smaller), w * smaller, h * smaller);
                    let y = if shading.flip { height as f32 - y - h } else { y };
                    gl.viewport_f32_slice(0, 1, &[[x, y, w, h].map(|side| side * big as f32)]);
                    // the GPU clips z, which the CPU did for what it placed
                    gl.disable(glow::DEPTH_CLAMP);
                    let range = if writes_depth { (0.0, 1.0) } else { mapped };
                    gl.depth_range_f32(range.0, range.1);
                    if moved != 0.0 {
                        gl.enable(glow::POLYGON_OFFSET_FILL);
                        gl.polygon_offset(0.0, moved * offset.unwrap_or(0.0));
                    }
                    if shading_data[FLAT_SWITCH] != 0 {
                        gl.enable(glow::CLIP_DISTANCE0);
                    } else {
                        gl.disable(glow::CLIP_DISTANCE0);
                    }
                    // 1 keeps triangles wound clockwise, 2 counterclockwise
                    if shading.cull != 0 {
                        gl.enable(glow::CULL_FACE);
                        gl.cull_face(if (shading.cull == 1) != shading.flip { glow::FRONT } else { glow::BACK });
                    } else {
                        gl.disable(glow::CULL_FACE);
                    }
                    // trace.txt on the card: each of the first draws written down b4 and after, w/ what it cost
                    let number = self.drawn[0];
                    let trace = self.trace && (number <= 60 || number % 500 == 0);
                    if trace {
                        log::info!("placa {number}: antes, {} indices, entrada {}, erro anterior 0x{:x}", shading.elements.count(), shading.unit.entry_point, gl.get_error());
                        gl.finish();
                    }
                    let at = Instant::now();
                    let count = shading.elements.count() as i32;
                    match shading.elements {
                        Elements::Triangles(_) => gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_INT, indices),
                        Elements::Raw { topology, indices: listed, .. } => {
                            let mode = match topology { 1 => glow::TRIANGLE_STRIP, 2 => glow::TRIANGLE_FAN, _ => glow::TRIANGLES };
                            match listed {
                                Some((_, short)) => gl.draw_elements(mode, count, if short { glow::UNSIGNED_SHORT } else { glow::UNSIGNED_BYTE }, indices),
                                None => gl.draw_arrays(mode, 0, count),
                            }
                        }
                    }
                    self.times.call += at.elapsed();
                    if moved != 0.0 {
                        gl.disable(glow::POLYGON_OFFSET_FILL);
                    }
                    if trace {
                        gl.finish();
                        let took = at.elapsed();
                        log::info!("placa {number}: depois, {took:.1?}, erro 0x{:x}", gl.get_error());
                        if took.as_secs() >= 3 {
                            log::info!("placa: lento demais, vertices voltam ao processador");
                            self.shades = false;
                        }
                    }
                }
            }

            if red || green || blue || alpha {
                self.surfaces[color].dirty = true;
                self.surfaces[color].version += 1;
            }
            if let Some(depth) = depth {
                if write || stencil.is_some() && writable {
                    self.surfaces[depth].dirty = true;
                    self.surfaces[depth].version += 1;
                }
            }
        }
        (self.floats, self.shading_data, self.uniform_words) = (floats, shading_data, words);
        // whole draws, the loads, textures and compiles they needed included
        self.times.draw += started.elapsed();
        Ok(true)
    }
}
