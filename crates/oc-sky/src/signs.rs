//! Everything with letters on it: the city's own shop, house and motel signs (`assets/sky/signs.json`), police stations, street
//! names, traffic signs and billboards. Posts look for a free place on the pavement, and their solids go to core.

use crate::{
    Roll,
    art::{self, Atlas, Faces, Sprite},
    look::HOURS,
    mesh::{Paint, Patches, code, facing, rgb},
    roads::{Arm, Roads, right, street_name},
    signals::Layout,
};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{Kind, Obb, World},
    export::{BoxRow, City},
};
use serde::Deserialize;
use std::f32::consts::{FRAC_PI_2, PI};

mod stops;
pub use stops::{booths, is_glass};

/// A lettered board on a wall.
#[derive(Clone, Debug)]
pub struct Board {
    pub text: String,
    /// Its middle.
    pub at: Vec3,
    pub size: Vec2,
    pub yaw: f32,
    pub ink: [u8; 3],
    pub back: [u8; 3],
    pub neon: bool,
    /// Opening-hours group: 0 always open, else the place in [`HOURS`] plus one.
    pub group: u8,
}

type Row = (String, f32, f32, f32, f32, f32, f32, String, String, u8, u8, f32, f32);
#[derive(Deserialize)]
struct File {
    schema: String,
    signs: Vec<Row>,
}

pub fn read(text: &str) -> Result<Vec<Board>, String> {
    let file: File = serde_json::from_str(text).map_err(|e| format!("signs.json: {e}"))?;
    if file.schema != "opencity-bevy.signs.v1" {
        return Err(format!("signs.json: schema {}", file.schema));
    }
    let hex = |s: &str| u32::from_str_radix(s, 16).map(rgb).map_err(|e| format!("signs.json: colour {s}: {e}"));
    file.signs
        .into_iter()
        .map(|(text, x, y, z, w, h, yaw, ink, back, neon, _, open, close)| {
            let group = HOURS.iter().position(|o| *o == [open, close]).map_or(0, |i| i as u8 + 1);
            Ok(Board {
                text,
                at: Vec3::new(x, y, z),
                size: Vec2::new(w, h),
                yaw,
                ink: hex(&ink)?,
                back: hex(&back)?,
                neon: neon == 1,
                group,
            })
        })
        .collect()
}

/// What glowing tubes are filled with.
const TUBES: [u32; 6] = [0xff3f8e, 0x35e6ff, 0xffb52e, 0x7dff5a, 0xff5a3c, 0xb77bff];

/// The city's boards as they hang there: almost half of those low over the pavements that shine all night are neon.
pub fn city() -> Result<Vec<Board>, String> {
    let mut boards = read(include_str!("../../../assets/sky/signs.json"))?;
    boards.extend(read(include_str!("../../../assets/sky/signs-larkhaven.json"))?);
    boards.iter_mut().for_each(tube);
    Ok(boards)
}

/// Those outside the city's own houses: in the wetland's village, on the beach and over the cash machines. What they hang on is built by
/// the crates of those places, as plain boxes; `src/join/signs.rs` of the game holds both against each other.
pub fn places() -> Result<Vec<Board>, String> {
    read(include_str!("../../../assets/sky/signs-places.json"))
}

/// Over the pavement, where it lights the street and wet ground mirrors it.
pub fn is_low(b: &Board) -> bool {
    b.at.y < 9.0 && b.size.x > 1.6
}

fn tube(b: &mut Board) {
    let mut roll = Roll(((b.at.x * 4.0) as i64 as u64).wrapping_mul(0x1_0000_01B3) ^ (b.at.z * 4.0) as i64 as u64);
    if b.neon || b.group != 0 || !is_low(b) || roll.unit() > 0.45 {
        return;
    }
    b.neon = true;
    b.ink = rgb(TUBES[((roll.unit() * TUBES.len() as f32) as usize).min(TUBES.len() - 1)]);
    b.back = [0x26, 0x24, 0x30];
}

const POLICE: u32 = 0x1d3f7a;
const RESCUE: u32 = 0x9e2931;
/// The blue bands and entrance boards of the police stations, and the red ones of the rescue stations, are blank in the export. Their
/// front is the side the entrance is on. The rescue station of Larkhaven is its hospital too.
fn stations(city: &City, band: u32) -> Vec<Board> {
    let boxes: Vec<&BoxRow> = city.tiles.iter().flat_map(|t| &t.boxes).filter(|b| b.colour == band).collect();
    let back = rgb(band);
    let mut out = Vec::new();
    for band in boxes.iter().filter(|b| b.size[0] > 40.0) {
        let near = |b: &&&BoxRow| (b.centre[0] - band.centre[0]).abs() < 1.0 && (b.centre[2] - band.centre[2]).abs() < 6.0;
        let Some(door) = boxes.iter().filter(near).find(|b| (b.size[0] - 3.6).abs() < 0.1 && b.size[1] > 1.0) else { continue };
        let front = (door.centre[2] - band.centre[2]).signum();
        let across = oc_city::outland::larkhaven(Vec2::new(band.centre[0], band.centre[2])).is_some();
        let district = match (band.centre[0] > 0.0, band.centre[2] > 0.0) {
            _ if across => "LARKHAVEN",
            (true, true) => "WREN",
            (false, true) => "MIDRISE",
            (false, false) => "CORRIDOR",
            (true, false) => "SUBURB",
        };
        let mut add = |text: String, b: &BoxRow, up: f32, size: Vec2| {
            out.push(Board {
                text,
                at: Vec3::from(b.centre) + Vec3::new(0.0, up, front * (b.size[2] / 2.0 + 0.03)),
                size,
                yaw: if front > 0.0 { 0.0 } else { PI },
                ink: rgb(0xf2f4f6),
                back,
                neon: false,
                group: 0,
            })
        };
        let (what, over) = match back == rgb(POLICE) {
            true => ("POLICE STATION", "POLICE"),
            false if across => ("HOSPITAL", "HOSPITAL"),
            false => ("FIRE & RESCUE", "RESCUE"),
        };
        add(format!("{district} {what}"), band, 0.0, Vec2::new(22.0, 1.1));
        // A white stripe runs over the lower part of the entrance board.
        add(over.into(), door, 0.28, Vec2::new(3.4, 1.0));
    }
    out
}

/// All signs, ready to draw.
pub struct Signs {
    pub atlas: Atlas,
    pub patches: Patches,
    pub solids: Vec<Obb>,
    /// How many of each: boards, street names, traffic signs, billboards.
    pub count: [usize; 4],
}

/// A flat picture that waits for its place in the atlas.
struct Flat {
    at: Vec3,
    yaw: f32,
    size: Vec2,
    face: Face,
    paint: Paint,
}
enum Face {
    Drawn(usize),
    Small(Sprite),
}

struct Builder<'a> {
    world: &'a World,
    roads: &'a Roads,
    faces: Faces,
    flats: Vec<Flat>,
    patches: Patches,
    solids: Vec<Obb>,
    taken: Vec<Vec2>,
    count: [usize; 4],
}

pub fn build(city: &City, world: &World, roads: &Roads, boards: &[Board], signals: &Layout) -> Signs {
    let mut b = Builder {
        world,
        roads,
        faces: Faces::default(),
        flats: Vec::new(),
        patches: Patches::default(),
        solids: Vec::new(),
        taken: signals.poles.iter().map(|p| Vec2::new(p.x, p.z)).collect(),
        count: [0; 4],
    };
    signals.build(&mut b.patches);
    for board in boards.iter().chain(&stations(city, POLICE)).chain(&stations(city, RESCUE)) {
        b.board(board);
    }
    b.quay_lamps(city);
    b.names_on_masts(signals);
    b.junctions();
    b.speed_limits();
    b.billboards();
    b.posters(city);
    b.stops(city);
    b.booths(city);
    let Builder { faces, flats, mut patches, solids, count, .. } = b;
    let atlas = faces.pack();
    for f in flats {
        let uv = match f.face {
            Face::Drawn(i) => atlas.face(i),
            Face::Small(s) => atlas.sprite(s),
        };
        patches.at(f.at).board(f.at, f.yaw, f.size, uv, f.paint);
    }
    Signs { atlas, patches, solids, count }
}

const WHITE: u32 = 0xffffff;
/// From the kerb to the middle of a post.
const BESIDE: f32 = 0.62;
/// The lower edge of a traffic sign. The camera behind somebody on the pavement passes below it.
pub const CLEAR: f32 = 2.4;

impl Builder<'_> {
    fn flat(&mut self, at: Vec3, yaw: f32, size: Vec2, face: usize, paint: Paint) {
        self.flats.push(Flat { at, yaw, size, face: Face::Drawn(face), paint });
    }

    fn board(&mut self, s: &Board) {
        let name = format!("{} {:?} {:?} {:?} {}", s.text, s.size, s.ink, s.back, s.neon);
        let face = self.faces.add(name, || art::sign(&s.text, s.size, s.ink, s.back, s.neon));
        let front = facing(s.yaw);
        let turns = art::turns(s.ink, s.back, s.neon);
        let (colour, extra) = if turns { (art::LIGHT, s.group + code::TURNS) } else { (WHITE, s.group) };
        // The board behind the letters is 4 cm deep.
        self.flat(s.at + front * 0.032, s.yaw, s.size, face, Paint::new(colour, code::SIGN).extra(extra));
        let side = Paint { colour: s.back.map(|v| v / 2), code: code::LIT, extra: 0 };
        self.patches.at(s.at).block(s.at, s.yaw, s.size.extend(0.06), 4 | 8 | 16 | 32, side);
        if s.neon {
            // Between the wall and the board, so that it shows round the letters and not on them.
            let paint = Paint { colour: s.ink, code: code::NIGHT, extra: 80 };
            let size = s.size * Vec2::new(1.4, 2.6);
            self.flats.push(Flat { at: s.at + front * 0.01, yaw: s.yaw, size, face: Face::Small(Sprite::Halo), paint });
        }
        if s.group == 0 && is_low(s) {
            let p = s.at + front * 0.5;
            let foot = p.with_y(self.world.ground(Vec2::new(p.x, p.z), 1.2, 0.0));
            // Of a panel only the letters shine, and less.
            let colour = if s.neon { s.ink } else { std::array::from_fn(|i| (s.ink[i] / 3).max(s.back[i] / 2)) };
            let half = (s.size.x * 0.45).min(3.0);
            self.patches.at(s.at).streak(foot, front, half, s.at.y - foot.y, colour);
        }
        self.count[0] += 1;
    }

    /// The lamps along the water stand upside down in it.
    fn quay_lamps(&mut self, city: &City) {
        for l in city.tiles.iter().flat_map(|t| &t.lamps).filter(|l| l.x > 585.0) {
            let foot = Vec3::new(l.bulb[0], -1.62, l.bulb[2]);
            self.patches.at(foot).streak(foot, Vec3::Y, 0.35, l.bulb[1] - foot.y, [255, 209, 128]);
        }
    }

    /// The street that is crossed hangs from the arm, readable from both sides.
    fn names_on_masts(&mut self, signals: &Layout) {
        for m in &signals.masts {
            let id = &signals.junctions[m.junction];
            let Some(j) = self.roads.junctions.iter().find(|j| j.id == *id) else { continue };
            let arms = self.roads.arms(j);
            let Some(cross) = arms.iter().find(|a| a.travel() / 2 != m.travel / 2) else { continue };
            let name = street_name(&cross.link.street);
            let (w, h) = self.plate_size(name);
            let scale = (0.36 / h).min((m.reach - 0.65) / w);
            let along = Vec3::new(m.way.x, 0.0, m.way.y);
            let at = m.foot + along * (w * scale / 2.0 + 0.2) + Vec3::Y * 4.98;
            self.plate(name, at, m.way.x.atan2(m.way.y) + FRAC_PI_2, scale);
        }
    }

    fn plate_size(&self, name: &str) -> (f32, f32) {
        ((art::width(name) + 6) as f32, 11.0)
    }
    fn plate(&mut self, name: &'static str, at: Vec3, yaw: f32, scale: f32) {
        let (w, h) = self.plate_size(name);
        let face = self.faces.add(format!("plate {name}"), || art::plate(name));
        for yaw in [yaw, yaw + PI] {
            self.flat(at + facing(yaw) * 0.015, yaw, Vec2::new(w, h) * scale, face, Paint::new(WHITE, code::CUT).extra(0));
        }
        self.count[1] += 1;
    }

    /// The first free place, `along` the pavement if the best one is taken.
    fn place(&self, best: Vec2, along: Vec2) -> Option<Vec2> {
        [0.0, 0.8, -0.8, 1.6, -1.6, 2.4, 3.2, 4.2].into_iter().map(|d| best + along * d).find(|p| self.free(*p))
    }
    fn free(&self, p: Vec2) -> bool {
        self.world.slide(p, 0.32, 0.4, CLEAR + 0.95).1.is_none() && self.taken.iter().all(|t| t.distance(p) > 0.9)
    }

    /// A post with its foot on the ground; returns that foot.
    fn post(&mut self, p: Vec2, height: f32, radius: f32) -> Vec3 {
        let foot = Vec3::new(p.x, self.world.ground(p, 0.6, 0.0), p.y);
        self.patches.at(foot).post(foot, radius, height, Paint::new(0x6b7074, code::LIT));
        let size = Vec3::new(radius * 2.0, height, radius * 2.0);
        self.solids.push(Obb::new(foot + Vec3::Y * height / 2.0, size, 0.0, 0.0, Kind::Solid));
        self.taken.push(p);
        foot
    }

    /// A traffic sign for those who drive `way`; its back is bare metal on two rails.
    fn sign_post(&mut self, best: Vec2, way: Vec2, face: usize, height: f32) {
        let Some(p) = self.place(best, -way) else { return };
        let (w, h) = self.faces.size(face);
        let size = Vec2::new(w as f32 / h as f32, 1.0) * height;
        let foot = self.post(p, CLEAR + height * 0.8, 0.04);
        let yaw = (-way.x).atan2(-way.y);
        let at = foot + Vec3::Y * (CLEAR + height / 2.0) + facing(yaw) * 0.06;
        self.flat(at, yaw, size, face, Paint::new(WHITE, code::CUT).extra(0));
        let back = self.faces.back(face);
        self.flat(at - facing(yaw) * 0.012, yaw + PI, size, back, Paint::new(WHITE, code::CUT).extra(0));
        self.count[2] += 1;
    }

    /// Stop and give-way signs, and street names on a corner where no signal has them.
    fn junctions(&mut self) {
        let roads = self.roads;
        let stop = self.faces.add("stop".into(), art::stop);
        let give_way = self.faces.add("give way".into(), art::give_way);
        for j in roads.junctions.iter().filter(|j| !j.turnaround && j.mode != "signal") {
            let arms = roads.arms(j);
            for a in arms.iter().filter(|a| must_give_way(&j.mode, a, &arms)) {
                let p = j.at() - a.way * (a.stand + 0.5) + right(a.way) * (a.kerb + BESIDE);
                self.sign_post(p, a.way, if j.mode == "stop" { stop } else { give_way }, 0.82);
            }
            let on = |axis: usize| arms.iter().find(|a| a.travel() / 2 == axis);
            let (Some(x), Some(z)) = (on(0), on(1)) else { continue };
            let corners = [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)];
            let corner = corners.map(|(sx, sz)| j.at() + Vec2::new(sx * (z.kerb + 1.0), sz * (x.kerb + 1.0)));
            // Big junctions have two such posts.
            let want = if x.rank().max(z.rank()) == 3 { 2 } else { 1 };
            let free: Vec<Vec2> = corner.into_iter().filter(|p| self.free(*p)).take(want).collect();
            for p in free {
                let foot = self.post(p, 3.3, 0.045);
                for (arm, up, yaw) in [(x, 2.92, 0.0), (z, 3.2, FRAC_PI_2)] {
                    self.plate(street_name(&arm.link.street), foot + Vec3::Y * up, yaw, 0.26 / 11.0);
                }
            }
        }
    }

    /// Behind each junction of a longer road.
    fn speed_limits(&mut self) {
        let roads = self.roads;
        for link in roads.links.iter().filter(|l| l.length > 90.0 && l.line.len() > 1) {
            let mph = roads.mph(link);
            let face = self.faces.add(format!("speed {mph}"), || art::speed_limit(mph));
            let (a, b) = (Vec2::from(link.line[0]), Vec2::from(link.line[link.line.len() - 1]));
            let side = roads.kerb(link) + BESIDE;
            for (from, to, stand) in [(a, b, link.stand_start), (b, a, link.stand_end)] {
                let way = (to - from).normalize_or_zero();
                self.sign_post(from + way * (stand + 18.0) + right(way) * side, way, face, 0.9);
            }
        }
    }

    /// Billboards beside the two big roads and on flat roofs, far from one another.
    fn billboards(&mut self) {
        const SIZE: Vec2 = Vec2::new(10.0, 4.4);
        let mut spots: Vec<(Vec2, f32, Vec2)> = Vec::new();
        let roads = self.roads;
        let lonely = |spots: &[(Vec2, f32, Vec2)], p: Vec2| spots.iter().all(|s| s.0.distance(p) > 150.0);
        for street in roads.streets.iter().filter(|s| s.line.len() > 1) {
            let big = street.id.contains("arterial");
            let (a, b) = (Vec2::from(street.line[0]), Vec2::from(street.line[street.line.len() - 1]));
            let way = (b - a).normalize_or_zero();
            let steps = (a.distance(b) / 9.0) as usize;
            let most = if big { 4 } else { 1 };
            let mut found = 0;
            for step in 3..steps.saturating_sub(2) {
                let on = a + way * step as f32 * 9.0;
                for way in [way, -way] {
                    let out = right(way);
                    if found == most {
                        break;
                    }
                    if big {
                        // On the ground, turned to those who come.
                        let (p, face) = (on + out * 21.0, (-way * 0.9 - out * 0.43).normalize());
                        let clear = roads.streets.iter().all(|s| s.id == street.id || off(s.line[0], s.line[s.line.len() - 1], p) > 17.0);
                        if clear
                            && lonely(&spots, p)
                            && p.x < 590.0
                            && self.world.rect_contact(p, face, Vec2::new(5.4, 1.0), 0.5, 10.0).is_none()
                        {
                            spots.push((p, self.world.ground(p, 0.5, 0.0), face));
                            found += 1;
                        }
                    } else if let Some((p, roof)) = self.roof(on, way, out).filter(|(p, _)| lonely(&spots, *p)) {
                        spots.push((p, roof, -out));
                        found += 1;
                    }
                }
            }
        }
        let mut roll = Roll(77);
        let first = (roll.unit() * art::BILLBOARDS as f32) as usize;
        for (i, (p, ground, face)) in spots.into_iter().enumerate() {
            let which = (first + i) % art::BILLBOARDS;
            let art = self.faces.add(format!("billboard {which}"), || art::billboard(which));
            let yaw = face.x.atan2(face.y);
            let (front, along) = (facing(yaw), right(face));
            // Above the ground people walk under it.
            let low = if ground < 1.0 { 3.6 } else { 1.0 };
            let middle = Vec3::new(p.x, ground + low + SIZE.y / 2.0, p.y);
            let wood = Paint::new(0x54585c, code::LIT);
            let shape = self.patches.at(middle);
            shape.block(middle, yaw, SIZE.extend(0.30), 62, wood);
            for x in [-3.2f32, 0.0, 3.2] {
                // Lamps on short arms below the picture.
                let lamp = middle + Vec3::new(along.x, 0.0, along.y) * x - Vec3::Y * (SIZE.y / 2.0 + 0.05) + front * 0.75;
                shape.block(lamp, yaw, Vec3::new(0.5, 0.12, 0.2), 63, wood);
                shape.block(lamp - front * 0.4, yaw, Vec3::new(0.06, 0.06, 0.8), 63, wood);
            }
            // Behind it, what holds it: three ribs and as many beams.
            let steel = Paint::new(0x8b9194, code::LIT);
            for k in [-1.0f32, 0.0, 1.0] {
                let rib = middle + Vec3::new(along.x, 0.0, along.y) * k * 3.0 - front * 0.21;
                shape.block(rib, yaw, Vec3::new(0.18, SIZE.y, 0.12), 62, steel);
                shape.block(middle + Vec3::Y * k * 1.6 - front * 0.18, yaw, Vec3::new(SIZE.x, 0.12, 0.06), 62, steel);
            }
            self.flat(middle + front * 0.165, yaw, SIZE, art, Paint::new(WHITE, code::SIGN).extra(0));
            for x in [-3.0, 3.0] {
                let foot = p + along * x;
                let height = low + 0.4;
                let base = Vec3::new(foot.x, ground, foot.y);
                self.patches.at(base).post(base, 0.16, height, wood);
                self.solids.push(Obb::new(base + Vec3::Y * height / 2.0, Vec3::new(0.32, height, 0.32), yaw, 0.0, Kind::Solid));
            }
            self.solids.push(Obb::new(middle, SIZE.extend(0.30), yaw, 0.0, Kind::Solid));
            self.count[3] += 1;
        }
    }

    /// The panel at the end of each bus shelter is a bare dark box in the export: a lit poster on either side of it.
    fn posters(&mut self, city: &City) {
        let mut done: Vec<Vec3> = Vec::new();
        for b in city.tiles.iter().flat_map(|t| &t.boxes).filter(|b| is_panel(b)) {
            let middle = Vec3::from(b.centre);
            // One stop is in the export twice.
            if done.iter().any(|d| d.distance(middle) < 0.5) {
                continue;
            }
            for (yaw, which) in [(b.yaw, done.len() * 3), (b.yaw + PI, done.len() * 3 + 5)] {
                let which = which % art::BILLBOARDS;
                let face = self.faces.add(format!("poster {which}"), || art::poster(which));
                let at = middle + facing(yaw) * (b.size[2] / 2.0 + 0.012);
                self.flat(at, yaw, POSTER, face, Paint::new(WHITE, code::SIGN).extra(0));
            }
            done.push(middle);
        }
    }

    /// A flat, empty roof of middle height beside a street, close to its edge.
    fn roof(&self, on: Vec2, way: Vec2, out: Vec2) -> Option<(Vec2, f32)> {
        (12..26).step_by(2).find_map(|far| {
            let p = on + out * far as f32;
            let y = self.world.ground(p, 24.0, 0.0);
            let flat = |along: f32, back: f32| (self.world.ground(p + way * along + out * back, 40.0, 0.0) - y).abs() < 0.05;
            let clear = || self.world.rect_contact(p, out, Vec2::new(5.4, 0.8), y + 0.7, y + 7.0).is_none();
            (y > 6.0 && [(5.2, 0.0), (-5.2, 0.0), (0.0, 1.2), (3.0, -0.6), (-3.0, -0.6)].iter().all(|(a, b)| flat(*a, *b)) && clear())
                .then_some((p, y))
        })
    }
}

const POSTER: Vec2 = Vec2::new(1.18, 1.77);
/// The advertising panel of a bus shelter.
pub fn is_panel(b: &BoxRow) -> bool {
    b.colour == 0x2c3136 && Vec3::from(b.size).distance(Vec3::new(1.32, 1.92, 0.14)) < 0.02
}

/// How far a point is from a street's middle line.
fn off(a: [f32; 2], b: [f32; 2], p: Vec2) -> f32 {
    let (a, b) = (Vec2::from(a), Vec2::from(b));
    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + (b - a) * t)
}

/// Everybody stops at a stop junction. Else the smaller road gives way; among equals the stem of a T, or the streets along z.
pub fn must_give_way(mode: &str, arm: &Arm, all: &[Arm]) -> bool {
    if mode == "stop" {
        return true;
    }
    let top = all.iter().map(|a| a.rank()).max().unwrap_or(0);
    if all.len() < 3 || arm.rank() < top {
        return all.len() >= 3;
    }
    if all.iter().any(|a| a.rank() < top) {
        return false;
    }
    match all.len() {
        3 => !all.iter().any(|a| a.way.dot(arm.way) < -0.9),
        _ => arm.travel() >= 2,
    }
}
