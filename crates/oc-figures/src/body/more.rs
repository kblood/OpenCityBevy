//! Sews what `crate::more` lists.

use super::*;
use crate::more::{Beard, CELLS, Feet, Frames, Mask, mix};

const DARK: u32 = 0x17181c;

/// The slice of a tube at a height between two of its rings, `over` outside it.
fn slice(rings: &[Ring], y: f32, over: f32) -> Ring {
    let i = rings.windows(2).position(|r| (r[1].at.y..=r[0].at.y).contains(&y)).unwrap_or(rings.len() - 2);
    let (a, b) = (rings[i], rings[i + 1]);
    let t = ((a.at.y - y) / (a.at.y - b.at.y)).clamp(0.0, 1.0);
    Ring { at: a.at.lerp(b.at, t), half: a.half.lerp(b.half, t) + Vec2::splat(over), skin: a.skin }
}

impl Tailor<'_> {
    pub(super) fn more(&mut self) {
        self.beard();
        self.frames();
        self.mask();
        self.shoes();
        self.tattoos();
        self.trimmings();
    }

    fn beard(&mut self) {
        let Some(beard) = self.l.more.beard else { return };
        let (on, hair) = (Skin::on(HEAD), self.l.hair);
        if matches!(beard, Beard::Moustache | Beard::Goatee) {
            let lip = self.face(0.0, 1.6115, 0.003);
            self.s.cube(lip, Vec3::new(0.056, 0.013, 0.014), on, hair);
        }
        match beard {
            Beard::Goatee => {
                let chin = self.face(0.0, 1.560, -0.002);
                self.s.cube(chin, Vec3::new(0.046, 0.050, 0.024), on, hair);
            }
            Beard::Long => {
                let chest = self.face(0.0, 1.470, -0.004);
                let (low, high) = (Vec2::new(0.040, 0.026), Vec2::new(0.098, 0.052));
                self.s.block(chest, low, high, 0.112, -0.012, Quat::IDENTITY, on, ALL, shade(hair, 0.92));
            }
            Beard::Stubble | Beard::Moustache => {}
        }
    }

    fn frames(&mut self) {
        let Some((frames, colour)) = self.l.more.frames else { return };
        let on = Skin::on(HEAD);
        if frames == Frames::Wide {
            let at = self.face(0.0, 1.648, -0.014);
            let size = Vec2::new(0.140, 0.046);
            self.s.block(at, size, size * 0.97, 0.030, 0.0, Quat::IDENTITY, on, ALL & !BACK, colour);
            return;
        }
        let (wide, high) = match frames {
            Frames::Reading => (0.0225, 0.0150),
            Frames::Round => (0.0205, 0.0195),
            _ => (0.0245, 0.0165),
        };
        for side in SIDE {
            let eye = self.face(side * 0.029, 1.662, 0.007);
            let (x, y) = (Vec3::X * wide, Vec3::Y * high);
            if frames == Frames::Round {
                // Cut corners: a cross of two plates.
                self.s.plate(eye, x * 0.62, y, on, colour);
                self.s.plate(eye + Vec3::Z * 0.0005, x, y * 0.62, on, colour);
            } else {
                self.s.plate(eye, x, y, on, colour);
            }
            if frames != Frames::Dark {
                let glass = mix(self.l.skin, 0xe8f0f4, 0.45);
                self.s.plate(eye + Vec3::Z * 0.002, x * 0.72, y * 0.66, on, glass);
                self.s.eye(eye + Vec3::Z * 0.004, 0.78, on, shade(glass, 0.80), eyes::iris(self.l));
            }
            // The arm back to the ear.
            let ear = self.skull(1.655, 0.004);
            let from = Vec3::new(side * ear.half.x, eye.y + 0.004, ear.at.z + 0.034);
            self.s.cube(from, Vec3::new(0.006, 0.007, 0.090), on, colour);
        }
        let bridge = self.face(0.0, 1.666, 0.010);
        self.s.plate(bridge, Vec3::X * 0.010, Vec3::Y * 0.003, on, colour);
    }

    fn mask(&mut self) {
        let Some((mask, colour)) = self.l.more.mask else { return };
        let on = Skin::on(HEAD);
        // The nose is under it too.
        let nose = |t: &mut Self, colour: u32, over: f32| {
            let at = t.face(0.0, 1.618, -0.004);
            let (low, high) = (Vec2::new(0.036 + over, 0.050 + over), Vec2::new(0.022 + over, 0.020 + over));
            t.s.block(at, low, high, 0.056, 0.0, Quat::IDENTITY, on, ALL & !BACK, colour);
        };
        match mask {
            Mask::Cloth => {
                self.shell(&[(1.536, 0.016), (1.590, 0.015), (1.642, 0.013)], false, |i, k| {
                    Some(if i == 1 || k % 2 == 0 { colour } else { shade(colour, 0.9) })
                });
                nose(self, colour, 0.004);
            }
            Mask::Knitted => {
                let rings = [(1.512, 0.014), (1.590, 0.013), (1.640, 0.013), (1.686, 0.013), (1.745, 0.014), (1.796, 0.012)];
                // Only the front between nose and brow stays open.
                self.shell(&rings, true, |i, k| match (i, k) {
                    (2, 0) => None,
                    (0, _) => Some(shade(colour, 0.85)),
                    _ => Some(colour),
                });
                nose(self, colour, 0.004);
            }
            Mask::Painted => {
                self.shell(&[(1.545, 0.014), (1.600, 0.017), (1.660, 0.018), (1.726, 0.013)], false, |_, k| {
                    matches!(k, 0 | 1 | 7).then_some(colour)
                });
                nose(self, shade(colour, 0.94), 0.006);
                for side in SIDE {
                    let eye = self.face(side * 0.030, 1.664, 0.022);
                    self.s.plate(eye, Vec3::X * 0.0145, Vec3::Y * 0.0100, on, DARK);
                    let cheek = self.face(side * 0.036, 1.622, 0.021);
                    self.s.plate(cheek, Vec3::X * 0.0085, Vec3::Y * 0.0085, on, 0xc65a4a);
                }
                let mouth = self.face(0.0, 1.594, 0.021);
                self.s.plate(mouth, Vec3::X * 0.024, Vec3::Y * 0.0055, on, 0x8f3038);
            }
        }
    }

    fn shoes(&mut self) {
        let l = self.l;
        let top = match l.more.feet {
            Feet::Plain => return,
            Feet::High => 0.165,
            Feet::Boots => 0.300,
            Feet::Sandals => 0.0,
        };
        let k = if l.woman { 0.90 } else { 1.0 };
        for (i, side) in SIDE.into_iter().enumerate() {
            if l.more.feet == Feet::Sandals {
                let at = Vec3::new(side * self.hips, 0.026, 0.100);
                let (low, high) = (Vec2::new(0.102, 0.050) * k, Vec2::new(0.090, 0.030) * k);
                self.s.block(at, low, high, 0.074, -0.022, Quat::IDENTITY, Skin::on(LEG[i] + 2), ALL & !UNDER, l.shoe);
                continue;
            }
            // Over the trousers, which are widest at the foot.
            let rings = [top, 0.06].map(|y| {
                let r = self.leg_ring(i, y, true);
                Ring { half: r.half + Vec2::splat(0.004), ..r }
            });
            self.s.tube(&rings, 6, 0.9, |_, _| Some(l.shoe));
            self.s.lid(&rings[0], 6, 0.9, true, shade(l.shoe, 0.7));
        }
    }

    fn tattoos(&mut self) {
        let (l, sleeve) = (self.l, self.w.sleeve);
        if sleeve < 1.0 {
            return;
        }
        // The very cuts of the arm itself, so that the ink bends with it.
        let shoulder = if sleeve > 1.2 && sleeve < 1.3 { sleeve } else { 1.28 };
        let top = if sleeve > 1.9 { 1.38 } else { sleeve - 0.004 };
        for (i, &bone) in ARM.iter().enumerate() {
            let Some(tattoo) = l.more.tattoos[i] else { continue };
            let arm = [1.40, shoulder, 1.14, 0.89].map(|y| self.arm_ring(i, y));
            let bend = |y: f32| if y < 1.14 { 0.5 + 0.5 * (1.14 - y) / 0.25 } else { 0.5 * (1.0 - (y - 1.14) / (shoulder - 1.14)) };
            let rings: Vec<Ring> = (0..=CELLS.0)
                .map(|row| {
                    let y = 0.905 + (top - 0.905) * row as f32 / CELLS.0 as f32;
                    Ring { skin: Hang::On(Skin::between(bone, bone + 1, bend(y))), ..slice(&arm, y, 0.002) }
                })
                .collect();
            let ink = mix(l.skin, 0x22324a, 0.78);
            self.s.tube(&rings, CELLS.1, 1.0, |row, side| tattoo.inked(row, side).then_some(ink));
        }
    }

    fn trimmings(&mut self) {
        let l = self.l;
        if let Some(colour) = l.more.stripes
            && self.w.open.is_none()
        {
            let body = [1.42, 1.29, 1.14, 1.00].map(|y| self.torso_ring(y));
            for (low, high) in [(1.035, 1.085), (1.175, 1.225), (1.320, 1.370)] {
                let rings = [low, high].map(|y| Ring { skin: Hang::On(torso_skin(y)), ..slice(&body, y, 0.0025) });
                self.s.tube(&rings, 8, TORSO_BOXY, |_, _| Some(colour));
            }
        }
        if l.more.pockets {
            for (i, side) in SIDE.into_iter().enumerate() {
                let leg = self.leg_ring(i, 0.66, true);
                let at = Vec3::new(side * (self.hips + leg.half.x), 0.585, 0.0);
                let size = Vec2::new(0.026, 0.100);
                self.s.block(at, size, size, 0.135, 0.0, Quat::IDENTITY, Skin::on(LEG[i]), ALL & !UNDER, shade(l.leg_cloth, 0.84));
            }
        }
        if l.more.bib {
            self.strip(false, 0.0, 0.098, &[0.98, 1.14, 1.30], 0.006, l.leg_cloth);
            for side in SIDE {
                self.strip(false, side * 0.078, 0.014, &[1.30, 1.42], 0.006, shade(l.leg_cloth, 0.85));
                self.strip(true, side * 0.070, 0.014, &[0.98, 1.14, 1.29, 1.42], 0.006, shade(l.leg_cloth, 0.85));
            }
        }
    }
}
