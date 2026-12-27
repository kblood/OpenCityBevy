//! Pixel letters for surfaces. Add them to the host mesh in its own material, once when the inscription changes.

use glam::{Vec2, Vec3};

pub const LETTERS: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
pub const LIMIT: usize = 16;

/// One character per row, whether entered from the keyboard or stepped with pad or mouse.
#[derive(Clone, Debug)]
pub struct EditLine<const N: usize> {
    pub letters: [u8; N],
    fresh: bool,
    pub typing: bool,
}

impl<const N: usize> EditLine<N> {
    pub fn new(initial: &str) -> Self {
        let mut letters = [b' '; N];
        for (to, c) in letters.iter_mut().zip(initial.bytes().filter(|&c| LETTERS.contains(char::from(c)))) {
            *to = c;
        }
        Self { letters, fresh: true, typing: false }
    }
    pub fn text(&self) -> String {
        self.letters.iter().copied().map(char::from).collect::<String>().trim().to_owned()
    }
    pub fn step(&mut self, row: usize, right: bool) {
        if let Some(c) = self.letters.get_mut(row) {
            self.fresh = false;
            self.typing = false;
            let at = LETTERS.find(char::from(*c)).unwrap_or(0);
            let by = if right { 1 } else { LETTERS.len() - 1 };
            *c = LETTERS.as_bytes()[(at + by) % LETTERS.len()];
        }
    }
    /// Typing from the first row replaces the suggestion. Pointing elsewhere edits in place.
    pub fn enter(&mut self, row: &mut usize, typed: &str) {
        for c in typed.chars().map(|c| c.to_ascii_uppercase()) {
            if c == '\u{8}' {
                *row = row.saturating_sub(1).min(N - 1);
                self.letters[*row] = b' ';
            } else if LETTERS.contains(c) && *row < N {
                if self.fresh && *row == 0 {
                    self.letters.fill(b' ');
                }
                self.letters[*row] = c as u8;
                *row += 1;
            } else {
                continue;
            }
            self.fresh = false;
            self.typing = true;
        }
    }
}

#[cfg(test)]
#[test]
fn typing_replaces_the_suggestion_and_can_mix_with_pad_steps() {
    let mut line = EditLine::<7>::new("MINE 01");
    let mut row = 0;
    line.enter(&mut row, "a b!\u{8}c12345");
    assert_eq!((row, line.text().as_str()), (7, "A C1234"));
    line.enter(&mut row, "\u{8}");
    line.step(row, false);
    assert_eq!(line.text(), "A C1239");
    line.step(0, false);
    assert_eq!(line.text(), "C1239");
}

/// Letters of 3 by 5 dots, top row first, the left dot is 4.
#[rustfmt::skip]
fn glyph(c: char) -> [u8; 5] {
    match c {
        'A' => [2, 5, 7, 5, 5], 'B' => [6, 5, 6, 5, 6], 'C' => [3, 4, 4, 4, 3], 'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7], 'F' => [7, 4, 6, 4, 4], 'G' => [3, 4, 5, 5, 3], 'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7], 'J' => [1, 1, 1, 5, 2], 'K' => [5, 5, 6, 5, 5], 'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5], 'N' => [6, 5, 5, 5, 5], 'O' => [7, 5, 5, 5, 7], 'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3], 'R' => [6, 5, 6, 5, 5], 'S' => [3, 4, 2, 1, 6], 'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7], 'V' => [5, 5, 5, 5, 2], 'W' => [5, 5, 7, 7, 5], 'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2], 'Z' => [7, 1, 2, 4, 7],
        '0' => [2, 5, 5, 5, 2], '1' => [2, 6, 2, 2, 7], '2' => [6, 1, 2, 4, 7], '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1], '5' => [7, 4, 6, 1, 6], '6' => [3, 4, 7, 5, 7], '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7], '9' => [7, 5, 7, 1, 6],
        _ => [0; 5],
    }
}

/// Horizontal runs of dots, centred on zero, y up. At most ten rectangles per letter.
pub fn line(text: &str, size: Vec2, mut run: impl FnMut(Vec2, Vec2)) {
    let count = text.chars().take(LIMIT).count();
    if count == 0 || size.min_element() <= 0.0 {
        return;
    }
    let wide = (count * 4 - 1) as f32;
    let dot = (size.x / wide).min(size.y / 5.0);
    for (i, c) in text.chars().take(count).enumerate() {
        for (row, bits) in glyph(c.to_ascii_uppercase()).into_iter().enumerate() {
            let mut x = 0;
            while x < 3 {
                let n = (x..3).take_while(|k| bits & (4 >> k) != 0).count();
                if n > 0 {
                    let lo = Vec2::new((i * 4 + x) as f32 - wide * 0.5, 1.5 - row as f32);
                    run(lo * dot, (lo + Vec2::new(n as f32, 1.0)) * dot);
                }
                x += n.max(1);
            }
        }
    }
}

/// A patch of a model seen from outside. Local x is the reader's right, y is up and z points out.
/// Keep only faces in the patch so a long line does not walk the whole model for every dot.
pub struct Surface {
    centre: Vec3,
    right: Vec3,
    up: Vec3,
    out: Vec3,
    faces: Vec<[Vec3; 3]>,
}

impl Surface {
    /// Unit axes, full width and height in metres. Only the side facing the reader is printed.
    pub fn new(body: &[[f32; 8]], centre: Vec3, right: Vec3, up: Vec3, size: Vec2) -> Self {
        let out = right.cross(up);
        let half = size * 0.5;
        let mut faces = Vec::new();
        for t in body.chunks_exact(3) {
            let face = [0, 1, 2].map(|i| {
                let p = Vec3::new(t[i][0], t[i][1], t[i][2]) - centre;
                Vec3::new(p.dot(right), p.dot(up), p.dot(out))
            });
            let [a, b, c] = face;
            let n = (b - a).cross(c - a);
            if n.z <= 0.2 * n.length() || a.z.max(b.z).max(c.z) < 0.0 {
                continue;
            }
            if overlaps(face, -half, half) {
                faces.push(face);
            }
        }
        Self { centre, right, up, out, faces }
    }

    /// Print in the middle of the patch. Lift is a small distance out from the paint to avoid flicker.
    pub fn write(&self, text: &str, size: Vec2, offset: Vec2, lift: f32, mut put: impl FnMut([Vec3; 3])) {
        line(text, size, |lo, hi| self.rect(lo + offset, hi + offset, lift, &mut put));
    }

    /// Clip to each face in its own plane, so the paint wraps over creases and stops at panel edges.
    pub fn rect(&self, lo: Vec2, hi: Vec2, lift: f32, mut put: impl FnMut([Vec3; 3])) {
        let place = |p: Vec3| self.centre + self.right * p.x + self.up * p.y + self.out * (p.z + lift);
        for &face in &self.faces {
            if !overlaps(face, lo, hi) {
                continue;
            }
            // Cutting a triangle with five planes leaves at most eight corners.
            let mut poly = [Vec3::ZERO; 8];
            poly[..3].copy_from_slice(&face);
            let mut n = 3;
            for (axis, sign, edge) in [(0, 1.0, lo.x), (0, -1.0, hi.x), (1, 1.0, lo.y), (1, -1.0, hi.y), (2, 1.0, 0.0)] {
                let old = poly;
                let mut a = old[n - 1];
                let end = n;
                n = 0;
                for &b in &old[..end] {
                    let (u, v) = ((a[axis] - edge) * sign, (b[axis] - edge) * sign);
                    if (u < 0.0 && v > 0.0) || (v < 0.0 && u > 0.0) {
                        poly[n] = a.lerp(b, u / (u - v));
                        n += 1;
                    }
                    if v >= 0.0 {
                        poly[n] = b;
                        n += 1;
                    }
                    a = b;
                }
                if n < 3 {
                    break;
                }
            }
            for i in 2..n {
                let [a, b, c] = [poly[0], poly[i - 1], poly[i]].map(place);
                // A clipped edge through a vertex can leave a zero-area sliver.
                if (b - a).cross(c - a).dot(self.out) > 1e-9 {
                    put([a, b, c]);
                }
            }
        }
    }
}

fn overlaps([a, b, c]: [Vec3; 3], lo: Vec2, hi: Vec2) -> bool {
    a.min(b).min(c).truncate().cmple(hi).all() && a.max(b).max(c).truncate().cmpge(lo).all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_fit_the_box_and_stop_at_sixteen() {
        let runs = |text: &str| {
            let mut v = Vec::new();
            line(text, Vec2::new(4.0, 0.6), |a, b| {
                assert!(a.cmpge(Vec2::new(-2.01, -0.31)).all() && b.cmple(Vec2::new(2.01, 0.31)).all());
                v.push((a, b));
            });
            v
        };
        assert_eq!(runs("abc 12"), runs("ABC 12"));
        assert_eq!(runs("WWWWWWWWWWWWWWWW"), runs("WWWWWWWWWWWWWWWWX"));
        assert!(runs("   ").is_empty());
        for c in LETTERS.trim().chars() {
            assert_ne!(glyph(c), [0; 5]);
        }
    }

    #[test]
    fn writing_wraps_and_does_not_bleed_through_to_the_back() {
        let vertex = |x, y, z| [x, y, z, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut body = Vec::new();
        for z in [1.0, -2.0] {
            let [a, b, c, d] = [vertex(-1.0, -1.0, z), vertex(1.0, -1.0, z), vertex(1.0, 1.0, z + 0.5), vertex(-1.0, 1.0, z)];
            body.extend([a, b, c, a, c, d, c, b, a, d, c, a]);
        }
        let patch = Surface::new(&body, Vec3::ZERO, Vec3::X, Vec3::Y, Vec2::ONE);
        let mut area = 0.0;
        patch.rect(Vec2::splat(-0.5), Vec2::splat(0.5), 0.01, |[a, b, c]| {
            for p in [a, b, c] {
                assert!((p.z - (1.26 + p.x.min(p.y) * 0.25)).abs() < 1e-5);
            }
            area += (b - a).cross(c - a).z * 0.5;
        });
        assert!((area - 1.0).abs() < 1e-5);
    }
}
