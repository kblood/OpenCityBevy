//! What the export leaves bare beside the pavement: the glass of the bus shelters, their timetables and a map, and on the plaza two
//! booths that are open and empty, which get a cash machine, a machine with snacks and an awning. No clerk is needed for either.

use super::*;
use crate::art::street;
use oc_city::export::HIDDEN;

/// A wall of a bus shelter. The export hides it for a pass for glass that this game does not have.
pub fn is_glass(b: &BoxRow) -> bool {
    b.colour == 0x3d4349 && b.flags & HIDDEN != 0 && (b.size[1] - 2.42).abs() < 0.02 && b.size[0].min(b.size[2]) < 0.1
}
/// The strip in the colour of the line along a shelter's roof.
fn is_strip(b: &BoxRow) -> bool {
    street::LINES.iter().any(|l| l.0 == b.colour) && b.size[0] < 0.02 && b.size[2] > 4.0
}
/// The case for the timetable on the pole of a stop.
fn is_case(b: &BoxRow) -> bool {
    b.colour == 0x2c3136 && Vec3::from(b.size).distance(Vec3::new(0.06, 0.42, 0.30)) < 0.02
}

/// The booths on the plaza: the middle of the back wall of each, and which way it is open. Their side walls tell.
pub fn booths<'a>(boxes: impl Iterator<Item = &'a BoxRow>) -> Vec<(Vec3, f32)> {
    let walls: Vec<_> = boxes.filter(|b| b.colour == 0x2f3d3b && (b.size[1] - 2.6).abs() < 0.02).collect();
    let backs = walls.iter().filter(|b| b.size[0] > 2.0);
    backs
        .filter_map(|back| {
            let at = Vec3::from(back.centre);
            let sides = walls.iter().filter(|b| b.size[0] < 0.2).map(|b| Vec3::from(b.centre) - at).filter(|to| to.length() < 2.0);
            let (count, to) = sides.fold((0, Vec3::ZERO), |(n, sum), to| (n + 1, sum + to));
            let yaw = if to.dot(facing(back.yaw)) > 0.0 { back.yaw } else { back.yaw + PI };
            (count == 2).then_some((at, yaw))
        })
        .collect()
}

impl Builder<'_> {
    /// Panes in the shelters, the times on the poles and in the shelters, and there a map too.
    pub(super) fn stops(&mut self, city: &City) {
        let (mut panes, mut strips, mut cases): (Vec<&BoxRow>, Vec<&BoxRow>, Vec<&BoxRow>) = Default::default();
        for b in city.tiles.iter().flat_map(|t| &t.boxes) {
            let list = match b {
                b if is_glass(b) => &mut panes,
                b if is_strip(b) => &mut strips,
                b if is_case(b) => &mut cases,
                _ => continue,
            };
            // One stop is in the export twice.
            if list.iter().all(|other| Vec3::from(other.centre).distance(b.centre.into()) > 0.2) {
                list.push(b);
            }
        }
        let line = |at: Vec3| {
            let near = strips.iter().min_by(|a, b| at.distance(a.centre.into()).total_cmp(&at.distance(b.centre.into())));
            street::LINES.into_iter().find(|l| near.is_some_and(|b| b.colour == l.0)).unwrap_or(street::LINES[0])
        };
        let times = |faces: &mut Faces, at: Vec3| {
            let (colour, number) = line(at);
            faces.add(format!("times {number}"), || street::times(number, colour))
        };
        let (pane, map) = (self.faces.add("pane".into(), street::pane), self.faces.add("map".into(), street::map));
        let (paper, frame) = (Paint::new(WHITE, code::SIGN).extra(0), Paint::new(0x3d4349, code::LIT));

        for b in panes {
            // A back wall runs along its own z and looks to the road along its x.
            let back = b.size[2] > b.size[0];
            let (long, yaw) = if back { (b.size[2], b.yaw + FRAC_PI_2) } else { (b.size[0], b.yaw) };
            let (middle, out, along) = (Vec3::from(b.centre), facing(yaw), facing(yaw + FRAC_PI_2));
            let bays = (long / 1.4).round().max(1.0);
            for i in 0..bays as usize {
                let at = middle + along * (long * ((i as f32 + 0.5) / bays - 0.5));
                self.flat(at, yaw, Vec2::new(long / bays, b.size[1]), pane, Paint::new(WHITE, code::PUFF));
            }
            if back {
                // The map hangs over the bench, the times at the end that is not the panel's.
                let sheet = times(&mut self.faces, middle);
                for (side, size, face) in [(0.0, Vec2::new(1.2, 0.6), map), (-1.4, Vec2::new(0.5, 0.66), sheet)] {
                    let at = middle + along * side + Vec3::Y * 0.28 + out * 0.07;
                    self.patches.at(at).block(at, yaw, (size + 0.04).extend(0.03), 63, frame);
                    self.flat(at + out * 0.025, yaw, size, face, paper);
                }
            }
        }
        for b in cases {
            let middle = Vec3::from(b.centre);
            let sheet = times(&mut self.faces, middle);
            for yaw in [b.yaw + FRAC_PI_2, b.yaw - FRAC_PI_2] {
                self.flat(middle + facing(yaw) * (b.size[0] / 2.0 + 0.012), yaw, Vec2::new(0.28, 0.37), sheet, paper);
            }
        }
    }

    pub(super) fn booths(&mut self, city: &City) {
        let machines = [self.faces.add("cash".into(), street::cash), self.faces.add("snacks".into(), street::snacks)];
        for (i, (back, yaw)) in booths(city.tiles.iter().flat_map(|t| &t.boxes)).into_iter().enumerate() {
            let (front, right) = (facing(yaw), facing(yaw + FRAC_PI_2));
            // So far to the right for whoever stands before it, up from the pavement, and out of the back wall's middle.
            let at = |r: f32, up: f32, f: f32| back + right * r + Vec3::Y * (up - 1.3) + front * f;
            let (lit, night) = (|hex: u32| Paint::new(hex, code::LIT), |hex: u32| Paint::new(hex, code::SIGN).extra(0));

            for (r, size, case, face) in
                [(-0.5, Vec3::new(0.86, 1.72, 0.5), 0x33495b, machines[0]), (0.48, Vec3::new(0.92, 1.84, 0.7), 0x6b2329, machines[1])]
            {
                let middle = at(r, 0.04 + size.y / 2.0, 0.07 + size.z / 2.0);
                self.patches.at(middle).block(middle, yaw, size, 4 | 8 | 16, lit(case));
                self.flat(middle + front * size.z / 2.0, yaw, size.truncate(), face, night(WHITE));
                self.solids.push(Obb::new(middle, size, yaw, 0.0, Kind::Solid));
            }
            // A lamp under the roof.
            let lamp = at(0.0, 2.58, 1.2);
            self.patches.at(lamp).block(lamp, yaw, Vec3::new(1.3, 0.05, 0.2), 47, night(0xfff0d0));

            // On the roof what there is to have, with a back for whoever comes from behind.
            let (size, over) = (Vec2::new(2.2, 0.42), at(0.0, 3.09, 2.3));
            self.board(&Board {
                text: "CASH & SNACKS".into(),
                at: over,
                size,
                yaw,
                ink: rgb(0xfff1c4),
                back: rgb(0x23504c),
                neon: false,
                group: 0,
            });
            self.patches.at(over).block(over - front * 0.04, yaw, size.extend(0.02), 2, lit(0x23302f));

            // Striped cloth before it, high enough to walk under.
            const STRIPES: usize = 8;
            let (wide, high, low) = (2.5, (2.80, 2.36), (2.56, 3.2));
            let shape = self.patches.at(back);
            for k in 0..STRIPES {
                let [a, b] = [k, k + 1].map(|k| wide * (k as f32 / STRIPES as f32 - 0.5));
                let cloth = lit(if k % 2 == 0 { 0xb8483a } else { 0xe6dfcc });
                let [c, d] = [a, b].map(|r| at(r, low.0, low.1));
                shape.quad(
                    [c, d, at(b, high.0, high.1), at(a, high.0, high.1)],
                    (Vec3::Y * 0.96 + front * 0.27).normalize(),
                    [0.0; 4],
                    cloth,
                );
                let fall = Vec3::Y * 0.17;
                shape.quad([c - fall, d - fall, d, c], front, [0.0; 4], cloth);
            }
            let cloth = Vec3::new(wide, 0.16, low.1 - high.1);
            self.solids.push(Obb::new(at(0.0, 2.64, (low.1 + high.1) / 2.0), cloth, yaw, 0.0, Kind::Solid));

            // Posters on the outside of its three walls.
            let sides = [(at(1.122, 1.35, 1.05), FRAC_PI_2), (at(-1.122, 1.35, 1.05), -FRAC_PI_2), (at(0.0, 1.35, -0.072), PI)];
            for (k, (middle, turn)) in sides.into_iter().enumerate() {
                let which = (i * 4 + k * 3 + 1) % art::BILLBOARDS;
                let face = self.faces.add(format!("poster {which}"), || art::poster(which));
                self.flat(middle, yaw + turn, POSTER, face, night(WHITE));
            }
        }
    }
}
