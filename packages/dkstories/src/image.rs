//! 1-bit PNG files: the stories' goldens, actual images and diff images. A pixel is one byte (0 dark, 1 lit) in memory.
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut encoder =
            png::Encoder::new(BufWriter::new(file), self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::One);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        let stride = self.width.div_ceil(8);
        let mut packed = vec![0u8; stride * self.height];
        for y in 0..self.height {
            for x in 0..self.width {
                if self.pixels[y * self.width + x] != 0 {
                    packed[y * stride + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
        writer.write_image_data(&packed).map_err(|e| e.to_string())
    }

    pub fn read(path: &Path) -> Result<Image, String> {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; reader.output_buffer_size().ok_or("image too large")?];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        if info.color_type != png::ColorType::Grayscale || info.bit_depth != png::BitDepth::One {
            return Err(format!("{}: not a 1-bit grayscale PNG", path.display()));
        }
        let (width, height) = (info.width as usize, info.height as usize);
        let stride = width.div_ceil(8);
        let mut pixels = vec![0u8; width * height];
        for y in 0..height {
            for x in 0..width {
                pixels[y * width + x] = buf[y * stride + x / 8] >> (7 - x % 8) & 1;
            }
        }
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    /// How this image differs from `other`: not at all, in size (no pixel comparison is meaningful), or in the pixels (the image of the differing ones, lit).
    pub fn diff(&self, other: &Image) -> Diff {
        if self.width != other.width || self.height != other.height {
            return Diff::Size;
        }
        let pixels: Vec<u8> = self
            .pixels
            .iter()
            .zip(&other.pixels)
            .map(|(a, b)| (a != b) as u8)
            .collect();
        if pixels.iter().all(|&p| p == 0) {
            return Diff::Same;
        }
        Diff::Pixels(Image {
            width: self.width,
            height: self.height,
            pixels,
        })
    }
}

pub enum Diff {
    Same,
    Size,
    Pixels(Image),
}
