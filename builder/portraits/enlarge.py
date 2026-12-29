# the CPU's drawing: nothing for the screens while nobody looks, and the top one closer up
p='zakuro/crates/zakuro-gpu/src/raster.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r('/// the viewport\'s left, bottom, width and height, none where','''/// are draws for the screens left out
pub static BLIND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// what the top screen's picture is looked at thru, in the buffer's own axes: how much closer, from where on
pub static CLOSER: std::sync::Mutex<Option<[f32; 4]>> = std::sync::Mutex::new(None);

/// is what's drawn in a screen's own picture, not one the title makes for itself
fn for_a_screen(registers: &[u32]) -> bool {
    viewport(registers).is_some_and(|(_, _, w, h)| w == 240.0 && (h == 400.0 || h == 320.0))
}

fn blind(registers: &[u32]) -> bool {
    for_a_screen(registers) && (BLIND.load(std::sync::atomic::Ordering::Relaxed) || {
        // a closer look is at the top screen alone
        viewport(registers).is_some_and(|(_, _, _, h)| h == 320.0) && CLOSER.lock().unwrap().is_some()
    })
}

/// the viewport as CLOSER has it, the buffer stays as big as it was
fn closer((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    match *CLOSER.lock().unwrap() {
        Some([across, up, left, bottom]) if (w, h) == (240.0, 400.0) => ((x - left) * across, (y - bottom) * up, w * across, h * up),
        _ => (x, y, w, h),
    }
}

/// the viewport's left, bottom, width and height, none where''')
r('''    let to_window = |vertex: &Vertex| {
        to_screen(vertex, viewport)''','''    let viewport = closer(viewport);
    let to_window = |vertex: &Vertex| {
        to_screen(vertex, viewport)''')
r('''    let (viewport_x, viewport_y, viewport_width, viewport_height) = viewport;

    let color_buffer_raw''','''    let (viewport_x, viewport_y, viewport_width, viewport_height) = closer(viewport);

    let color_buffer_raw''')
r('''    if vertex_count == 0 || vertex_count > 0x1_0000 {
        return 0;
    }

    // the vertex work another''','''    if vertex_count == 0 || vertex_count > 0x1_0000 {
        return 0;
    }
    if blind(registers) {
        return vertex_count;
    }

    // the vertex work another''')
r('''    log::trace!("immediate draw: {} vertices''','''    if blind(registers) {
        return vertices.len() as u32;
    }
    log::trace!("immediate draw: {} vertices''')
open(p,'w').write(s)
p='zakuro/crates/zakuro-gpu/src/lib.rs'; s=open(p).read()
import re
r('        let output_tiled = input_linear != (flags & (1 << 5) != 0);\n','''        let output_tiled = input_linear != (flags & (1 << 5) != 0);
        // blind: only what goes on to be drawn from matters, not what a screen shows
        if !output_tiled && BLIND.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
''')
print(re.findall(r'.*mod raster;',s)); s+='\npub use raster::{BLIND, CLOSER};\n'; open(p,'w').write(s)
