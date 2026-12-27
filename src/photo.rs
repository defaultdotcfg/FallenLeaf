//! L and R together take the title's photo; the same picture goes onto the card too, bigger, as a PNG

/// frames from the press till the picture is there, drawn as big as it gets
const DRAWN: u32 = 5;

#[derive(Default)]
pub struct Photo {
    before: bool,
    left: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// from the next picture on it's drawn at the most
    Big,
    Take,
}

impl Photo {
    /// `both` are down and go to the title
    pub fn step(&mut self, both: bool) -> Do {
        let pressed = both & !std::mem::replace(&mut self.before, both);
        if self.left > 0 {
            self.left -= 1;
            return if self.left == 0 { Do::Take } else { Do::Nothing };
        }
        if pressed {
            self.left = DRAWN;
            return Do::Big;
        }
        Do::Nothing
    }
}

/// RGBA pixels as a PNG file's bytes
pub fn png(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    let rgb: Vec<u8> = pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_photo_a_press() {
        let mut photo = Photo::default();
        assert_eq!(photo.step(false), Do::Nothing);
        assert_eq!(photo.step(true), Do::Big);
        let did: Vec<Do> = (0..60).map(|_| photo.step(true)).filter(|&did| did != Do::Nothing).collect();
        assert_eq!(did, [Do::Take]);
        photo.step(false);
        assert_eq!(photo.step(true), Do::Big);
    }

    #[test]
    fn the_file_holds_the_picture() {
        let pixels: Vec<u8> = (0..64 * 32 * 4).map(|i| if i % 4 == 3 { 255 } else { (i * 7 % 251) as u8 }).collect();
        let file = png(&pixels, 64, 32).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap();
        let mut back = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut back).unwrap();
        assert!(back.chunks_exact(3).eq(pixels.chunks_exact(4).map(|p| &p[..3])));
    }
}
