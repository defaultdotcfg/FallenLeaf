//! what's on the window: the title's two screens and what's cut out of the second one
use crate::{belt, board, overlay};
use glow::HasContext;
use zakuro_common::Screen;

/// a sheet's pixels onto a texture the size of them, byte for byte. Once that's done, `number` where the CPU sees it
const SHEET_FRAGMENT: &str = "#version 430 core
layout(std430, binding = 7) buffer Sheets { uint words[]; };
uniform uint first;
uniform uint wide;
uniform uint number;
uniform uint done;
out vec4 color;
void main() {
    if (number != 0u) {
        words[done] = number;
        color = vec4(0.0);
        return;
    }
    uvec2 at = uvec2(gl_FragCoord.xy);
    color = unpackUnorm4x8(words[first + at.y * wide + at.x]);
}";
const SHEET_VERTEX: &str = "#version 430 core
void main() { gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0); }";
const SHEETS: usize = 4;

/// pixels handed to the GPU in memory it reads itself. glTexSubImage2D has the driver's thread finish all it was given
/// first, and so does glFenceSync: here the GPU writes a number down once it's thru w/ a sheet, and one it isn't thru w/
/// is never written on
pub struct Sheets {
    program: glow::Program,
    vertex_array: glow::VertexArray,
    buffer: glow::Buffer,
    map: *mut u8,
    /// where the draw that only writes the number goes
    sink: glow::Framebuffer,
    size: (i32, i32),
    uniforms: [Option<glow::UniformLocation>; 3],
    /// the number each sheet waits for, and the last one given
    pub waits: std::cell::Cell<([u32; SHEETS], u32)>,
}

impl Sheets {
    unsafe fn new(gl: &glow::Context, width: i32, height: i32) -> Result<Sheets, String> {
        let program = Window::program(gl, SHEET_VERTEX, SHEET_FRAGMENT)?;
        let pixels = (width * height * 4) as usize * SHEETS;
        // GL_MAP_READ_BIT, GL_MAP_WRITE_BIT, GL_MAP_PERSISTENT_BIT and GL_MAP_COHERENT_BIT
        let access = 0x1 | 0x2 | 0x40 | 0x80;
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(glow::COPY_WRITE_BUFFER, Some(buffer));
        gl.buffer_storage(glow::COPY_WRITE_BUFFER, (pixels + SHEETS * 4) as i32, None, access);
        let map = gl.map_buffer_range(glow::COPY_WRITE_BUFFER, 0, (pixels + SHEETS * 4) as i32, access);
        gl.bind_buffer(glow::COPY_WRITE_BUFFER, None);
        if map.is_null() {
            return Err("o buffer nao abre".to_owned());
        }
        std::ptr::write_bytes(map.add(pixels), 0, SHEETS * 4);
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, 1, 1);
        let sink = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(sink));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.use_program(Some(program));
        gl.uniform_1_u32(gl.get_uniform_location(program, "wide").as_ref(), width as u32);
        gl.use_program(None);
        let uniforms = ["first", "number", "done"].map(|name| gl.get_uniform_location(program, name));
        Ok(Sheets { program, vertex_array: gl.create_vertex_array()?, buffer, map, sink, size: (width, height), uniforms, waits: Default::default() })
    }

    /// false, w/ nothing done, when the GPU still has all of them
    unsafe fn put(&self, gl: &glow::Context, framebuffer: glow::Framebuffer, pixels: &[u8]) -> bool {
        let (width, height) = self.size;
        let length = (width * height * 4) as usize;
        let (mut waits, last) = self.waits.get();
        let told = self.map.add(length * SHEETS) as *const u32;
        let free = (0..SHEETS).find(|&at| std::ptr::read_volatile(told.add(at)) == waits[at]);
        let Some(at) = free.filter(|_| pixels.len() == length) else { return false };
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.map.add(at * length), length);
        std::sync::atomic::fence(std::sync::atomic::Ordering::Release);
        let number = last % 0x7FFF_FFFF + 1;
        waits[at] = number;
        self.waits.set((waits, number));
        // the renderer sets all of these anew for each of its draws
        for state in [glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::CULL_FACE, glow::COLOR_LOGIC_OP, glow::BLEND] {
            gl.disable(state);
        }
        gl.color_mask(true, true, true, true);
        gl.use_program(Some(self.program));
        gl.bind_vertex_array(Some(self.vertex_array));
        gl.bind_buffer_base(glow::SHADER_STORAGE_BUFFER, 7, Some(self.buffer));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(framebuffer));
        gl.viewport(0, 0, width, height);
        gl.uniform_1_u32(self.uniforms[0].as_ref(), (at * length / 4) as u32);
        gl.uniform_1_u32(self.uniforms[1].as_ref(), 0);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        // all of the sheet is read b4 the number is written
        gl.memory_barrier(glow::SHADER_STORAGE_BARRIER_BIT);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.sink));
        gl.viewport(0, 0, 1, 1);
        gl.uniform_1_u32(self.uniforms[1].as_ref(), number);
        gl.uniform_1_u32(self.uniforms[2].as_ref(), (length * SHEETS / 4 + at) as u32);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.memory_barrier(glow::CLIENT_MAPPED_BUFFER_BARRIER_BIT);
        gl.bind_buffer_base(glow::SHADER_STORAGE_BUFFER, 7, None);
        gl.use_program(None);
        true
    }
}

/// a quarter of a big triangle's worth: the viewport is where the picture goes, its first row on top
const BOARD_VERTEX: &str = "#version 330 core
out vec2 at;
void main() {
    vec2 corner = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
    at = vec2(corner.x, 1.0 - corner.y);
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}";
const BOARD_FRAGMENT: &str = "#version 330 core
uniform sampler2D picture;
in vec2 at;
out vec4 color;
void main() { color = textureLod(picture, at, 0.0); }";

/// the second screen in squares of this many pixels: only what changed of it is made again
const SQUARE: usize = 8;
const ACROSS: usize = 320 / SQUARE;
const DOWN: usize = 240 / SQUARE;
/// more pieces than this and one around them all is less work
const MOST_PIECES: usize = 32;

/// which squares of the bigger picture aren't what the smaller one has now
struct Stale {
    pixels: Vec<u8>,
    squares: [bool; ACROSS * DOWN],
}

impl Stale {
    /// the smaller one is about to have these
    fn changed(&mut self, pixels: &[u8]) {
        if self.pixels.len() != pixels.len() {
            self.pixels = pixels.to_vec();
            self.squares = [true; ACROSS * DOWN];
            return;
        }
        for (at, (old, new)) in self.pixels.chunks_exact(SQUARE * 4).zip(pixels.chunks_exact(SQUARE * 4)).enumerate() {
            if old != new {
                // a pixel is seen up to two away from it
                let (column, row, line) = (at % ACROSS, at / ACROSS / SQUARE, at / ACROSS % SQUARE);
                let rows = row - (line < 2 && row > 0) as usize..=(row + (line >= SQUARE - 2) as usize).min(DOWN - 1);
                for row in rows {
                    self.squares[row * ACROSS + column.saturating_sub(1)..=row * ACROSS + (column + 1).min(ACROSS - 1)].fill(true);
                }
            }
        }
        self.pixels.copy_from_slice(pixels);
    }

    /// the stale ones the window is about to show, as rectangles: left, top, right, bottom in squares. No longer stale after
    fn take(&mut self, shown: &[[i32; 4]]) -> Vec<[usize; 4]> {
        let mut wanted = [false; ACROSS * DOWN];
        for &[x0, y0, x1, y1] in shown {
            // (one more pixel all around, the window's filter reads it)
            let square = |at: i32, most: usize| (at.max(0) as usize / SQUARE).min(most - 1);
            for row in square(y0.min(y1) - 1, DOWN)..=square(y0.max(y1), DOWN) {
                wanted[row * ACROSS + square(x0.min(x1) - 1, ACROSS)..=row * ACROSS + square(x0.max(x1), ACROSS)].fill(true);
            }
        }
        let mut pieces: Vec<[usize; 4]> = Vec::new();
        for row in 0..DOWN {
            let mut column = 0;
            while column < ACROSS {
                let first = column;
                while column < ACROSS && wanted[row * ACROSS + column] && self.squares[row * ACROSS + column] {
                    column += 1;
                }
                if first == column {
                    column += 1;
                    continue;
                }
                match pieces.iter_mut().find(|piece| piece[0] == first && piece[2] == column && piece[3] == row) {
                    Some(above) => above[3] = row + 1,
                    None => pieces.push([first, row, column, row + 1]),
                }
            }
        }
        if pieces.len() > MOST_PIECES {
            pieces = vec![pieces.iter().fold([ACROSS, DOWN, 0, 0], |all, one| [all[0].min(one[0]), all[1].min(one[1]), all[2].max(one[2]), all[3].max(one[3])])];
        }
        for &[left, top, right, bottom] in &pieces {
            (top..bottom).for_each(|row| self.squares[row * ACROSS + left..row * ACROSS + right].fill(false));
        }
        pieces
    }
}

/// how many times its size the second screen's picture is made again at for what's cut out of it, on a window of 720 rows
/// and on one of 1080
const BIGGER: [i32; 2] = [3, 4];

/// the screens onto the window thru GL, the top one filling it, the bottom one over it:
/// small in the corner, hidden or large in the middle
pub struct Window {
    pub gl: glow::Context,
    /// where it all goes, none for the window itself
    pub target: Option<glow::Framebuffer>,
    /// onto a target the way it goes onto the window, for the bench
    pub direct: bool,
    /// how many rows the window has, 720 or 1080. All the places here are told on a page of 1280x720
    pub tall: std::cell::Cell<i32>,
    /// how pixels get to the second screen's texture w/o waiting for the driver's thread, none the old way
    pub sheets: Option<Sheets>,
    /// how many went the old way
    pub waited: std::cell::Cell<u32>,
    /// per screen its texture, the framebuffer to blit it from and its size
    screens: [(glow::Texture, glow::Framebuffer, i32, i32); 2],
    /// darkens what's on the window, none when it can't be had
    veil: Option<(glow::Program, glow::VertexArray)>,
    /// lays a picture w/ alpha over the window
    cutout: Option<glow::Program>,
    /// what makes the second screen's picture again BIGGER times its size, w/ sharp edges: the program, and the texture
    /// and framebuffer it goes to per window size
    hone: Option<Hone>,
    /// something said for a while over all else, low in the middle: its texture and size
    notice: std::cell::Cell<Option<(glow::Texture, i32, i32)>>,
    /// the belt that goes under the pockets, the same way
    strip: std::cell::Cell<Option<(glow::Texture, i32, i32)>>,
    /// a message is under the board, which makes room for it
    pub above: std::cell::Cell<bool>,
    /// which of the two has the picture
    honing: std::cell::Cell<usize>,
    /// what the second screen's texture has: the look it's from, and if it's the cut out one. Handing pixels to the
    /// driver's thread waits for it
    held: std::cell::Cell<Option<(u32, bool)>>,
    stale: std::cell::RefCell<Stale>,
    /// how many squares were made again
    pub honed: std::cell::Cell<u32>,
}

struct Hone {
    program: glow::Program,
    how: Option<glow::UniformLocation>,
    to: [(glow::Texture, glow::Framebuffer); 2],
    vertex_array: glow::VertexArray,
}

impl Window {
    pub fn new(gl: glow::Context) -> Window {
        // SAFETY: the caller's context is current on this thread
        unsafe {
            let screens = [(400, 240), (320, 240)].map(|(width, height)| {
                let texture = gl.create_texture().expect("texture");
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, width, height);
                let framebuffer = gl.create_framebuffer().expect("framebuffer");
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
                gl.framebuffer_texture_2d(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
                (texture, framebuffer, width, height)
            });
            let veil = Self::veil(&gl).map_err(|error| log::warn!("sem fundo escurecido: {error}")).ok();
            let cutout = Self::program(&gl, BOARD_VERTEX, BOARD_FRAGMENT).map_err(|error| log::warn!("sem recorte: {error}")).ok();
            let hone = Self::hone(&gl).map_err(|error| log::warn!("sem quadros refeitos: {error}")).ok();
            let sheets = Sheets::new(&gl, 320, 240).map_err(|error| log::warn!("a segunda tela vai do jeito antigo: {error}")).ok();
            Window { gl, target: None, direct: false, tall: std::cell::Cell::new(720), honing: Default::default(), notice: Default::default(), strip: Default::default(), above: Default::default(), sheets, waited: Default::default(), screens, veil, cutout, hone, held: Default::default(), stale: std::cell::RefCell::new(Stale { pixels: Vec::new(), squares: [true; ACROSS * DOWN] }), honed: Default::default() }
        }
    }

    unsafe fn hone(gl: &glow::Context) -> Result<Hone, String> {
        let [vertex, fragment] = zakuro_gpu::Gpu::gl_hone();
        // this picture never repeats, and going around takes divisions the GPU has no instruction for: 64 a pixel
        let ahead = ["how.x == 1 ? (at.x + size.x) % size.x : ", "how.y == 1 ? (at.y + size.y) % size.y : "];
        if ahead.iter().any(|part| !fragment.contains(part)) {
            log::warn!("o filtro da segunda tela mudou, vai com as divisoes");
        }
        let fragment = &fragment.replace(ahead[0], "").replace(ahead[1], "");
        let program = Self::program(gl, vertex, fragment)?;
        let make = |times: i32| -> Result<_, String> {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, 320 * times, 240 * times);
            let framebuffer = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            Ok((texture, framebuffer))
        };
        let to = [make(BIGGER[0])?, make(BIGGER[1])?];
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(Hone { program, how: gl.get_uniform_location(program, "how"), to, vertex_array: gl.create_vertex_array()? })
    }

    /// one triangle over everything, half black
    unsafe fn veil(gl: &glow::Context) -> Result<(glow::Program, glow::VertexArray), String> {
        let program = Self::program(
            gl,
            "#version 330 core\nvoid main() { gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0); }",
            "#version 330 core\nout vec4 color;\nvoid main() { color = vec4(0.0, 0.0, 0.0, 0.45); }",
        )?;
        Ok((program, gl.create_vertex_array()?))
    }

    unsafe fn program(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
        let program = gl.create_program()?;
        for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }

    /// a screen's pixels into its texture, which is left bound. The window's framebuffer is too
    unsafe fn put(&self, screen: usize, pixels: &[u8]) {
        let gl = &self.gl;
        let (texture, framebuffer, width, height) = self.screens[screen];
        if screen == 1 && self.hone.is_some() {
            self.stale.borrow_mut().changed(pixels);
        }
        let sent = screen == 1 && self.sheets.as_ref().is_some_and(|sheets| sheets.put(gl, framebuffer, pixels));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.target);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        if !sent {
            self.waited.set(self.waited.get() + (screen == 1) as u32);
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, width, height, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(pixels)));
        }
    }

    /// puts that up from the next picture on, none takes it down. The colours come multiplied by the alpha
    pub fn tell(&self, notice: Option<(&[u8], i32, i32)>) {
        self.keep(&self.notice, notice);
    }

    /// the belt as it's to be from the next picture on, whenever the pockets are up
    pub fn belt(&self, strip: Option<(&[u8], i32, i32)>) {
        self.keep(&self.strip, strip);
    }

    fn keep(&self, place: &std::cell::Cell<Option<(glow::Texture, i32, i32)>>, notice: Option<(&[u8], i32, i32)>) {
        let gl = &self.gl;
        // SAFETY: a texture of our own the size of the pixels
        unsafe {
            if let Some((old, ..)) = place.take() {
                gl.delete_texture(old);
            }
            let Some((pixels, width, height)) = notice.filter(|(pixels, width, height)| pixels.len() == (width * height * 4) as usize) else { return };
            let Ok(texture) = gl.create_texture() else { return };
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, width, height);
            for (name, value) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, width, height, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(pixels)));
            place.set(Some((texture, width, height)));
        }
    }

    unsafe fn draw_kept(&self, kept: Option<(glow::Texture, i32, i32)>, left: Option<i32>, bottom: i32) {
        let gl = &self.gl;
        let (Some((texture, width, height)), Some(program), Some((_, vertex_array))) = (kept, self.cutout, self.veil) else { return };
        for state in [glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::CULL_FACE, glow::COLOR_LOGIC_OP] {
            gl.disable(state);
        }
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.target);
        gl.color_mask(true, true, true, true);
        gl.viewport(left.unwrap_or((self.tall.get() * 16 / 9 - width) / 2), bottom, width, height);
        gl.enable(glow::BLEND);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(program));
        gl.bind_vertex_array(Some(vertex_array));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.bind_sampler(0, None);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.disable(glow::BLEND);
        gl.use_program(None);
    }

    /// all but the swap
    pub fn show(&self, system: &mut zakuro_core::System, layout: u32, corner: &[u8], look: u32, over: Option<(overlay::Found, &[u8])>, pick: Option<board::Target>, map_pick: usize) {
        let gl = &self.gl;
        let tall = self.tall.get();
        let on = |at: i32| overlay::on(at, tall);
        let wide = on(1280);
        // SAFETY: each screen's pixels are its texture's size
        unsafe {
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.target);
            // the rasterizer draws w/ the scissor on, leave it that way
            gl.disable(glow::SCISSOR_TEST);
            gl.color_mask(true, true, true, true);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.active_texture(glow::TEXTURE0);
            // (5:3 onto 16:9, about 7% wider)
            let below = match layout {
                0 => [952, 248, 1272, 8],
                1 => [0, 0, 0, 0],
                _ => [160, 720, 1120, 0],
            };
            let places = [[0, 720, 1280, 0], below].map(|place| place.map(on));
            // window rows count from the bottom, the images' from the top
            for ((&(texture, framebuffer, width, height), [x0, y0, x1, y1]), screen) in self.screens.iter().zip(places).zip([Screen::Top, Screen::Bottom]) {
                if x0 == x1 {
                    continue;
                }
                // straight from the GPU's copy where it has the newest
                // (in the corner the picture last looked at, a newer one may be a dialog's by now)
                let looked = screen == Screen::Bottom && layout == 0 && corner.len() == (width * height * 4) as usize;
                if let Some((addr, stride)) = system.screen_buffer(screen).filter(|_| !looked) {
                    if (self.target.is_none() || self.direct) && system.gpu.gl_present(addr, stride, screen.width(), self.target, [x0, y1, x1 - x0, y0 - y1]) {
                        continue;
                    }
                }
                let read = if looked { Vec::new() } else { system.read_screen(screen) };
                let pixels = if looked { corner } else { &read[..] };
                gl.disable(glow::SCISSOR_TEST);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.target);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                if !looked || self.held.get() != Some((look, false)) {
                    self.put(screen as usize, pixels);
                    if screen == Screen::Bottom {
                        self.held.set(looked.then_some((look, false)));
                    }
                }
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
                gl.blit_framebuffer(0, 0, width, height, x0, y0, x1, y1, glow::COLOR_BUFFER_BIT, glow::LINEAR);
            }
            // the second screen's prompt or answers over the top one
            // cut out of the very picture they were found in, or a box that just left would show what's behind it
            if let Some((found, pixels)) = over {
                let (texture, framebuffer, width, height) = self.screens[1];
                let cuts: Vec<overlay::Cut> = found.cuts.into_iter().flatten().collect();
                gl.disable(glow::SCISSOR_TEST);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.target);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                if self.held.replace(Some((look, found.board.is_some()))) != Some((look, found.board.is_some())) {
                    self.put(1, pixels);
                }
                let size = (tall > 720) as usize;
                let bigger = BIGGER[size];
                if let Some(Hone { program, how, to, vertex_array }) = &self.hone {
                    let (program, big, vertex_array) = (*program, to[size].1, *vertex_array);
                    if self.honing.replace(size) != size {
                        // the other one is empty, or has an older picture
                        self.stale.borrow_mut().squares = [true; ACROSS * DOWN];
                    }
                    let mut shown: Vec<[i32; 4]> = cuts.iter().flat_map(|cut| cut.blits()).map(|(from, _)| from).collect();
                    if found.board.is_some() {
                        shown.push([0, 0, width, height]);
                    }
                    let pieces = self.stale.borrow_mut().take(&shown);
                    if !pieces.is_empty() {
                        for state in [glow::DEPTH_TEST, glow::STENCIL_TEST, glow::CULL_FACE, glow::COLOR_LOGIC_OP, glow::BLEND] {
                            gl.disable(state);
                        }
                        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(big));
                        gl.viewport(0, 0, width * bigger, height * bigger);
                        gl.use_program(Some(program));
                        gl.uniform_4_i32(how.as_ref(), 0, 0, bigger, 0);
                        gl.bind_sampler(0, None);
                        gl.bind_vertex_array(Some(vertex_array));
                        gl.enable(glow::SCISSOR_TEST);
                        for piece in pieces {
                            let [left, top, right, bottom] = piece.map(|at| at as i32 * SQUARE as i32 * bigger);
                            gl.scissor(left, top, right - left, bottom - top);
                            gl.draw_arrays(glow::TRIANGLES, 0, 3);
                            self.honed.set(self.honed.get() + ((piece[2] - piece[0]) * (piece[3] - piece[1])) as u32);
                        }
                        gl.disable(glow::SCISSOR_TEST);
                        gl.use_program(None);
                        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.target);
                    }
                }
                let (texture, framebuffer, times) = self.hone.as_ref().map_or((texture, framebuffer, 1), |hone| (hone.to[size].0, hone.to[size].1, bigger));
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
                // the map stands over a darkened scene, or the two get mixed up
                if let (Some((program, vertex_array)), true) = (self.veil, found.map || found.board.is_some()) {
                    // the renderer sets all of these anew for each of its draws
                    for state in [glow::SCISSOR_TEST, glow::DEPTH_TEST, glow::STENCIL_TEST, glow::CULL_FACE, glow::COLOR_LOGIC_OP] {
                        gl.disable(state);
                    }
                    gl.viewport(0, 0, wide, tall);
                    gl.enable(glow::BLEND);
                    gl.blend_equation(glow::FUNC_ADD);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.use_program(Some(program));
                    gl.bind_vertex_array(Some(vertex_array));
                    // twice behind the clock, whose question's balloon is right under it
                    // (and never over a message)
                    for _ in 0..if self.above.get() || found.board == Some(board::Board::Aside) { 0 } else { 1 + found.board.is_some_and(board::Board::clock) as u32 } {
                        gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    }
                    if let (Some(program), Some(shown)) = (self.cutout, found.board) {
                        let [left, top, right, bottom] = board::place(shown, self.above.get()).0.map(on);
                        gl.viewport(left, tall - bottom, right - left, bottom - top);
                        gl.enable(glow::SCISSOR_TEST);
                        gl.scissor(left, tall - bottom, right - left, bottom - top);
                        // (its colours come multiplied)
                        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                        gl.use_program(Some(program));
                        gl.bind_sampler(0, None);
                        for (name, value) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
                        }
                        gl.draw_arrays(glow::TRIANGLES, 0, 3);
                        gl.disable(glow::SCISSOR_TEST);
                    }
                    gl.disable(glow::BLEND);
                    gl.use_program(None);
                }
                for ([x0, y0, x1, y1], [left, top, right, bottom]) in cuts.iter().flat_map(|cut| cut.blits()) {
                    let [left, top, right, bottom] = [left, top, right, bottom].map(on);
                    gl.blit_framebuffer(x0 * times, y0 * times, x1 * times, y1 * times, left, tall - top, right, tall - bottom, glow::COLOR_BUFFER_BIT, glow::LINEAR);
                }
                if found.board == Some(board::Board::Pockets) && !self.above.get() {
                    let [left, top, _, high] = belt::PLACE;
                    self.draw_kept(self.strip.get(), Some(on(left)), tall - on(top + high));
                }
                // letters are painted a run at a time, the renderer sets the scissor's box anew per draw
                gl.enable(glow::SCISSOR_TEST);
                for ([left, top, right, bottom], [r, g, b]) in cuts.iter().flat_map(|cut| cut.paint(pixels, tall)).chain(found.ring(map_pick, tall)).chain(pick.map(|t| overlay::ring_around(t.from, t.radius, tall)).into_iter().flatten()) {
                    gl.scissor(left, tall - bottom, right - left, bottom - top);
                    gl.clear_color(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                gl.scissor(0, 0, wide, tall);
            }
            self.draw_kept(self.notice.get(), None, on(24));
            gl.enable(glow::SCISSOR_TEST);
        }
    }
}
