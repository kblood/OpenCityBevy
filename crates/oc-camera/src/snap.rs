//! A small picture, and its file: a PNG that carries a line about itself.

use std::{
    borrow::Cow,
    io::{BufRead, Cursor, Seek},
};

/// The key of our line in the PNG.
const KEY: &str = "OpenCity";
/// Larger files are not ours.
const MOST_DOTS: u32 = 4096;

/// Rows from the top, three bytes a dot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snap {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

impl Snap {
    pub fn new(w: u32, h: u32) -> Snap {
        Snap { w, h, rgb: vec![0; (w * h * 3) as usize] }
    }

    /// From the four bytes a dot of the graphics card; `None` when the sizes do not fit.
    pub fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Option<Snap> {
        if w == 0 || h == 0 || rgba.len() != w as usize * h as usize * 4 {
            return None;
        }
        Some(Snap { w, h, rgb: rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect() })
    }

    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y.min(self.h - 1) * self.w + x.min(self.w - 1)) * 3) as usize;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    pub fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            let i = ((y as u32 * self.w + x as u32) * 3) as usize;
            self.rgb[i..i + 3].copy_from_slice(&c);
        }
    }

    /// Not over this size, in the same shape. Each new dot is the mean of the dots it covers.
    pub fn shrink(&self, most_w: u32, most_h: u32) -> Snap {
        let by = (self.w as f32 / most_w as f32).max(self.h as f32 / most_h as f32);
        if by <= 1.0 {
            return self.clone();
        }
        let size = |n: u32| ((n as f32 / by).round() as u32).max(1);
        let (w, h) = (size(self.w), size(self.h));
        let mut out = Snap::new(w, h);
        let span = |i: u32, n: u32, all: u32| {
            let from = i * all / n;
            from..((i + 1) * all / n).max(from + 1).min(all)
        };
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut n) = ([0u32; 3], 0);
                for sy in span(y, h, self.h) {
                    for sx in span(x, w, self.w) {
                        let c = self.at(sx, sy);
                        (0..3).for_each(|k| sum[k] += u32::from(c[k]));
                        n += 1;
                    }
                }
                out.set(x as i32, y as i32, sum.map(|s| (s / n) as u8));
            }
        }
        out
    }

    /// Each dot as a square of `by` dots, so that the pixels stay pixels on a large screen.
    pub fn enlarge(&self, by: u32) -> Snap {
        let by = by.max(1);
        let mut rgb = Vec::with_capacity(self.rgb.len() * (by * by) as usize);
        for row in self.rgb.chunks_exact(self.w as usize * 3) {
            let wide: Vec<u8> = row.chunks_exact(3).flat_map(|p| std::iter::repeat_n(p, by as usize).flatten().copied()).collect();
            (0..by).for_each(|_| rgb.extend_from_slice(&wide));
        }
        Snap { w: self.w * by, h: self.h * by, rgb }
    }

    /// The PNG file, with a line of text in it.
    pub fn png(&self, line: &str) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.w, self.h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        if !line.is_empty() {
            encoder.add_itxt_chunk(KEY.into(), line.into()).map_err(|e| e.to_string())?;
        }
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&self.rgb).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }

    /// Reads what [`Snap::png`] wrote.
    pub fn read(bytes: &[u8]) -> Result<(Snap, String), String> {
        let mut reader = open(Cursor::new(bytes))?;
        let (w, h) = (reader.info().width, reader.info().height);
        let line = line(reader.info());
        let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
        let frame = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
        data.truncate(frame.buffer_size());
        let rgb: Cow<[u8]> = match frame.color_type {
            png::ColorType::Rgb => data.into(),
            png::ColorType::Rgba => data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
            _ => return Err("not our kind of picture".into()),
        };
        if frame.bit_depth != png::BitDepth::Eight || rgb.len() != (w * h * 3) as usize {
            return Err("not our kind of picture".into());
        }
        Ok((Snap { w, h, rgb: rgb.into_owned() }, line))
    }
}

/// Only the line in a file, without the picture.
pub fn read_line(from: impl BufRead + Seek) -> Result<String, String> {
    Ok(line(open(from)?.info()))
}

fn open<R: BufRead + Seek>(from: R) -> Result<png::Reader<R>, String> {
    let reader = png::Decoder::new(from).read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 || info.width > MOST_DOTS || info.height > MOST_DOTS {
        return Err("not our size".into());
    }
    Ok(reader)
}

fn line(info: &png::Info) -> String {
    info.utf8_text.iter().find(|t| t.keyword == KEY).and_then(|t| t.get_text().ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checks(w: u32, h: u32) -> Snap {
        let mut s = Snap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                s.set(x as i32, y as i32, if (x / 2 + y / 2) % 2 == 0 { [200, 100, 0] } else { [0, 50, 100] });
            }
        }
        s
    }

    #[test]
    fn a_picture_and_its_line_survive_the_file() {
        let snap = checks(16, 8);
        let file = snap.png("{\"place\":\"Quay\"} · ok").unwrap();
        assert_eq!(Snap::read(&file).unwrap(), (snap.clone(), "{\"place\":\"Quay\"} · ok".into()));
        assert_eq!(read_line(Cursor::new(&file)).unwrap(), "{\"place\":\"Quay\"} · ok");
        assert_eq!(Snap::read(&snap.png("").unwrap()).unwrap().1, "");
        assert!(Snap::read(b"not a picture").is_err() && Snap::read(&file[..40]).is_err());
    }

    #[test]
    fn shrinking_takes_the_mean_and_enlarging_keeps_the_dots() {
        let small = checks(16, 8).shrink(4, 4);
        assert_eq!((small.w, small.h), (4, 2), "the shape stays");
        assert!(small.rgb.chunks_exact(3).all(|c| c == [100, 75, 50]), "each covers two of either colour");
        assert_eq!(checks(16, 8).shrink(100, 100), checks(16, 8));
        let big = checks(3, 2).enlarge(3);
        assert_eq!((big.w, big.h, big.rgb.len()), (9, 6, 162));
        assert_eq!((big.at(5, 4), big.at(6, 5)), (checks(3, 2).at(1, 1), checks(3, 2).at(2, 1)));
        assert!(Snap::from_rgba(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).is_some_and(|s| s.rgb == [1, 2, 3, 4, 5, 6]));
        assert!(Snap::from_rgba(2, 1, &[0; 7]).is_none());
    }
}
