//! What the library's calls cost, one kind at a time. Whoever groups the work of a picture needs to know this.

use super::*;
use std::time::Instant;

/// Quads in one full call.
const FULL: u32 = PIECE / 4;

impl MiniGl {
    /// Wants a city handed over and one picture drawn, whose projection it goes on using.
    pub fn costs(&mut self) {
        const STILL: Matrix = [0x3F80_0000, 0, 0, 0, 0, 0x3F80_0000, 0, 0, 0, 0, 0x3F80_0000, 0, 0, 0, 0, 0x3F80_0000];
        // Small quads 20 m ahead: towards the eye, away from it, and behind the eye.
        let grid = |turned: bool, z: f32| -> Vec<Vertex> {
            let quad = |i: u32| {
                let (x, y) = ((i % 16) as f32 - 8.0, (i / 16) as f32 - 8.0);
                let mut c = [(x, y), (x + 0.8, y), (x + 0.8, y + 0.8), (x, y + 0.8)];
                if turned {
                    c.reverse();
                }
                c.map(|(x, y)| Vertex {
                    place: [x, y, z].map(f32::to_bits),
                    uv: [(x * 0.1).to_bits(), (y * 0.1).to_bits()],
                    rgba: [200, 120, 60, 255],
                })
            };
            (0..FULL).flat_map(quad).collect()
        };
        let (facing, away, behind) = (grid(false, -20.0), grid(true, -20.0), grid(false, 20.0));
        let in_order: Vec<u16> = (0..PIECE as u16).collect();
        // Every other quad first, so that no two neighbours follow each other.
        let mixed: Vec<u16> =
            (0..FULL as u16).map(|q| q * 2 % FULL as u16 + q * 2 / FULL as u16).flat_map(|q| (0..4).map(move |k| q * 4 + k)).collect();
        let wide: Vec<u32> = in_order.iter().map(|&i| i as u32).collect();
        let (firsts, fours): (Vec<u32>, Vec<u32>) = (0..FULL).map(|q| (q * 4, 4)).unzip();

        println!("each measured with its picture finished, the best of three; microseconds");
        self.frame("nothing", 1, |_| ());
        // Colours that change at every dot, half see-through, and the same with long runs.
        let wild: Vec<u16> = (0..(TILE * TILE) as u16).map(|i| i << 4 | 8).collect();
        let calm: Vec<u16> = wild.iter().map(|p| p & 0xF008).collect();
        for (name, picture) in [("wild", &wild), ("calm", &calm)] {
            self.frame(&format!("a {name} tile made ready by us"), 8, |gl| {
                (0..8).for_each(|_| _ = std::hint::black_box(gl.widen(picture.iter().copied())));
            });
        }
        self.tile(0, &wild);
        for high in [TILE, TILE / 4, 1] {
            self.frame(&format!("{high} rows of a tile sent"), 8, |gl| (0..8).for_each(|_| gl.send(Area::new(0, 0, TILE, high))));
        }
        self.frame("8 tiles sent, one after the other", 8, |gl| {
            for id in 0..8 {
                gl.tile(id, &wild);
            }
        });
        for (name, mode) in [("as the library sets it", 0), ("smart", 0x7012), ("automatic", 0x7010), ("by hand", 0x7011)] {
            step(&format!("next: calls, locking {name}"));
            if mode != 0 {
                call!(self, LockMode, mode);
            }
            let by_hand = mode == 0x7011;
            if by_hand {
                call!(self, LockDisplay);
            }
            call!(self, LoadMatrixf, STILL.as_ptr());
            self.skin(0);
            self.point(facing.as_ptr());
            let arrays = |gl: &mut MiniGl, calls: u32, quads: u32| {
                for i in 0..calls {
                    call!(gl, DrawArrays, QUADS, (i * quads % FULL) * 4, quads * 4);
                }
            };
            self.frame("a call of 1 quad", 256, |gl| arrays(gl, 256, 1));
            self.frame("a call of 16 quads", 64, |gl| arrays(gl, 64, 16));
            self.frame("a call of 256 quads", 8, |gl| arrays(gl, 8, FULL));
            if mode == 0 {
                self.point(away.as_ptr());
                self.frame("a call of 256 quads that face away", 8, |gl| arrays(gl, 8, FULL));
                self.point(behind.as_ptr());
                self.frame("a call of 256 quads behind the eye", 8, |gl| arrays(gl, 8, FULL));
                self.point(facing.as_ptr());
                self.skin(1);
                self.frame("a call of 256 quads with a texture", 8, |gl| arrays(gl, 8, FULL));
                self.skin(0);
                step("next: lists of corners, 16 bits");
                let elements = |gl: &mut MiniGl, list: &[u16]| {
                    for _ in 0..8 {
                        call!(gl, DrawElements, QUADS, PIECE, 0x1403, list.as_ptr());
                    }
                };
                self.frame("a list of 256 quads in order", 8, |gl| elements(gl, &in_order));
                self.frame("a list of 256 quads out of order", 8, |gl| elements(gl, &mixed));
                step("next: lists of corners, 32 bits");
                self.frame("the same with 32 bits, in order", 8, |gl| {
                    for _ in 0..8 {
                        call!(gl, DrawElements, QUADS, PIECE, 0x1405, wide.as_ptr());
                    }
                });
                step("next: many ranges in one call");
                self.frame("256 ranges of 1 quad in one call", 8, |gl| {
                    for _ in 0..8 {
                        call!(gl, MultiDrawArrays, QUADS, firsts.as_ptr(), fours.as_ptr(), FULL);
                    }
                });
                step("next: changes between calls");
                self.frame("a change of texture alone", 256, |gl| (0..256).for_each(|i| gl.skin(i & 1)));
                self.frame("a change of texture and 1 quad", 256, |gl| {
                    for i in 0..256 {
                        gl.skin(i & 1);
                        call!(gl, DrawArrays, QUADS, i as u32 * 4, 4);
                    }
                });
                self.skin(0);
                self.frame("the same texture named again", 256, |gl| (0..256).for_each(|_| gl.skin(0)));
                self.frame("a matrix pushed, multiplied, popped", 256, |gl| {
                    for _ in 0..256 {
                        gl.model(Some(&STILL));
                        gl.model(None);
                    }
                });
                self.frame("a matrix loaded", 256, |gl| {
                    for _ in 0..256 {
                        call!(gl, LoadMatrixf, STILL.as_ptr());
                    }
                });
                self.frame("a matrix loaded and 1 quad", 256, |gl| {
                    for i in 0..256u32 {
                        call!(gl, LoadMatrixf, STILL.as_ptr());
                        call!(gl, DrawArrays, QUADS, i * 4, 4);
                    }
                });
                // Our own side: the corners of the quads that are seen copied one behind the other.
                let mut out = Vec::with_capacity(PIECE as usize);
                self.frame("256 quads copied by us", 8, |_| {
                    for _ in 0..8 {
                        out.clear();
                        for q in mixed.chunks_exact(4) {
                            out.extend_from_slice(&facing[q[0] as usize..][..4]);
                        }
                        std::hint::black_box(&out);
                    }
                });
            }
            if by_hand {
                call!(self, UnlockDisplay);
            }
        }
        let vertices = std::mem::take(&mut self.vertices);
        self.vertices(vertices);
        match self.error() {
            0 => step("costs: done"),
            e => step(&format!("costs: done, the library reports error {e:#x}")),
        }
    }

    fn frame(&mut self, name: &str, calls: u32, mut work: impl FnMut(&mut MiniGl)) {
        let mut best = u32::MAX;
        for _ in 0..3 {
            call!(self, Clear, 0x4100);
            call!(self, Finish);
            let t = Instant::now();
            work(self);
            call!(self, Finish);
            best = best.min(t.elapsed().as_micros() as u32);
            call!(self, SwitchDisplay);
        }
        let tenths = best * 10 / calls;
        println!("{:6}.{}  {name}", tenths / 10, tenths % 10);
    }
}
