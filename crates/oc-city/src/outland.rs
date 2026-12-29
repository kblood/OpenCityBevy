//! The land outside the city: a wetland north of it and three islands in the bay, as numbers. Everybody who asks how high the
//! ground is, where water stands or where one can walk, sail or drive asks here, so that all of them get the same answer. What
//! stands on this land is the crate `oc-wilds`.
//!
//! The wetland is a rectangle cut out of the open country. Its ground lies a hand's breadth under the sea; a road, a track and some
//! knolls rise out of it, and channels are dug into it. Where a channel meets the sea there is a gap in the headland's wall.

use glam::{Vec2, Vec3};

/// Still water, the same as in the bay.
pub const SEA: f32 = -2.0;
/// The wetland, least and greatest corner. Its east side is the headland's face.
pub const MARSH: (Vec2, Vec2) = (Vec2::new(84.0, -1000.0), Vec2::new(659.0, -700.0));
/// The open country is left out of the drawing here; it reaches a little past the face, as the country does.
pub const HOLE: [f32; 4] = [84.0, -1000.0, 661.5, -700.0];
/// From and to along the headland's face: the gap for boats.
pub const MOUTH: (f32, f32) = (-950.0, -920.0);
/// So much of the sea's waves reaches the wetland. The shader in `assets/water/water.wesl` has the same number.
const LAPS: f32 = 0.06;

/// Where the slopes of knolls and roads end under the mud.
const FOOT: f32 = -2.6;
/// The country's edge goes down to the mud within so many metres, more or less.
const RIM: f32 = 24.0;
/// The sides of a road.
const SHOULDER: f32 = 0.33;
const CHANNEL_BED: f32 = SEA - 1.6;
const CHANNEL_SIDE: f32 = 0.45;
/// Wheels go down to here, still dry.
const TYRES: f32 = -1.7;
/// The ground under the feet of somebody who just stopped swimming.
const WADE: f32 = SEA - 0.8;

fn smooth(high: f32, x: f32) -> f32 {
    let t = (x / high).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A rise in the mud: level inside `flat` of its radii.
#[derive(Clone, Copy, Debug)]
pub struct Knoll {
    pub at: Vec2,
    pub radii: Vec2,
    pub top: f32,
    pub flat: f32,
}
impl Knoll {
    /// 0 in the middle, 1 at the rim.
    pub fn ring(&self, p: Vec2) -> f32 {
        ((p - self.at) / self.radii).length()
    }
    fn height(&self, p: Vec2) -> f32 {
        let ring = self.ring(p);
        if ring >= 1.0 { f32::MIN } else { FOOT + (self.top - FOOT) * ((1.0 - ring) / (1.0 - self.flat)).min(1.0) }
    }
}
const fn knoll(x: f32, z: f32, rx: f32, rz: f32, top: f32, flat: f32) -> Knoll {
    Knoll { at: Vec2::new(x, z), radii: Vec2::new(rx, rz), top, flat }
}

/// Where the road ends: the village's yard.
pub const LANDING: Knoll = knoll(205.0, -815.0, 26.0, 22.0, 0.0, 0.68);
pub const CAMP: Knoll = knoll(150.0, -935.0, 38.0, 28.0, 0.0, 0.7);
pub const TRAILHEAD: Knoll = knoll(212.0, -756.0, 14.0, 10.0, 0.0, 0.6);
/// Only boats get here.
pub const HUMMOCK: Knoll = knoll(434.0, -838.0, 22.0, 16.0, -0.9, 0.6);
/// The first four are above; the others carry mangroves.
pub const KNOLLS: [Knoll; 11] = [
    LANDING,
    CAMP,
    TRAILHEAD,
    HUMMOCK,
    knoll(520.0, -965.0, 16.0, 11.0, -1.5, 0.4),
    knoll(610.0, -800.0, 24.0, 16.0, -1.4, 0.4),
    knoll(470.0, -738.0, 18.0, 12.0, -1.5, 0.4),
    knoll(350.0, -928.0, 15.0, 10.0, -1.5, 0.4),
    knoll(152.0, -850.0, 20.0, 14.0, -1.3, 0.4),
    knoll(580.0, -972.0, 20.0, 10.0, -1.4, 0.4),
    knoll(562.0, -752.0, 20.0, 14.0, -1.4, 0.4),
];

const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

/// From the end of the north avenue to the village. The avenue ends at z -612.
pub const ROAD: [Vec2; 8] = [
    v(0.0, -611.0),
    v(0.0, -672.0),
    v(14.0, -706.0),
    v(44.0, -730.0),
    v(90.0, -742.0),
    v(150.0, -748.0),
    v(205.0, -768.0),
    v(205.0, -815.0),
];
pub const ROAD_HALF: f32 = 4.5;
/// A dirt track from the road to the camp.
pub const TRACK: [Vec2; 5] = [v(90.0, -742.0), v(104.0, -800.0), v(110.0, -860.0), v(128.0, -915.0), v(150.0, -935.0)];
pub const TRACK_HALF: f32 = 3.0;

/// A way for boats: its middle line and half its width from bank to bank, the shallow sides included.
pub type Channel = (&'static [Vec2], f32);
pub const CHANNELS: [Channel; 4] = [
    // In from the sea to the village.
    (&[v(705.0, -935.0), v(640.0, -935.0), v(560.0, -930.0), v(480.0, -900.0), v(400.0, -905.0), v(330.0, -880.0), v(270.0, -850.0)], 14.0),
    // A loop through the north.
    (&[v(560.0, -930.0), v(540.0, -860.0), v(500.0, -800.0), v(420.0, -770.0), v(370.0, -800.0), v(335.0, -835.0), v(290.0, -848.0)], 11.0),
    // A creek to the back of the camp.
    (&[v(400.0, -905.0), v(390.0, -950.0), v(330.0, -965.0), v(250.0, -955.0), v(190.0, -930.0)], 9.0),
    // Past the hummock.
    (&[v(480.0, -900.0), v(470.0, -850.0), v(420.0, -770.0)], 10.0),
];
/// The open water in front of the village.
pub const LAGOON: (Vec2, Vec2) = (v(262.0, -845.0), v(34.0, 26.0));

/// The nearest point of a line of points.
pub fn nearest_on(line: &[Vec2], p: Vec2) -> Vec2 {
    let on = |w: &[Vec2]| {
        let way = w[1] - w[0];
        w[0] + way * ((p - w[0]).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0)
    };
    line.windows(2).map(on).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap_or(p)
}

/// How deep the channels are dug at a place; far above the ground where there is none.
fn dug(p: Vec2) -> f32 {
    let pond = CHANNEL_BED + 13.5 * (((p - LAGOON.0) / LAGOON.1).length() - 0.7).max(0.0);
    CHANNELS.iter().fold(pond, |low, (line, half)| {
        let off = nearest_on(line, p).distance(p) - half * 0.4;
        low.min(CHANNEL_BED + CHANNEL_SIDE * off.max(0.0))
    })
}

/// The share of the open sea's waves at a place in the wetland: hardly any, but at the mouth they come in. The shader has a copy.
pub fn laps(p: Vec2) -> f32 {
    let mouth = CHANNEL_BED + CHANNEL_SIDE * ((p.y - (MOUTH.0 + MOUTH.1) / 2.0).abs() - 5.6).max(0.0);
    LAPS + (smooth(2.2, SEA - mouth) - LAPS).max(0.0) * smooth(34.0, p.x - 625.0)
}

/// Whether a place lies in the wetland's rectangle.
pub fn marsh(p: Vec2) -> bool {
    p.x >= MARSH.0.x && p.x <= MARSH.1.x && p.y >= MARSH.0.y && p.y <= MARSH.1.y
}

/// The wetland's ground. Ask only where [`marsh`] says yes.
pub fn lay(p: Vec2) -> f32 {
    let inside = (p - MARSH.0).min_element().min((MARSH.1 - p).min_element());
    let mud = -2.36 + 0.11 * (p.x * 0.043 + 1.0).sin() * (p.y * 0.051).cos() + 0.09 * (p.x * 0.11 + p.y * 0.087).sin();
    let mut high = mud * smooth(RIM * (1.0 + 0.4 * (p.x * 0.047 + p.y * 0.061).sin()), inside);
    for k in &KNOLLS {
        high = high.max(k.height(p));
    }
    for (line, half) in [(&ROAD[..], ROAD_HALF), (&TRACK[..], TRACK_HALF)] {
        high = high.max((-SHOULDER * (nearest_on(line, p).distance(p) - half).max(0.0)).max(FOOT));
    }
    high.min(dug(p))
}

/// An island: a beach all round, and level land inside.
#[derive(Clone, Copy, Debug)]
pub struct Isle {
    pub at: Vec2,
    pub radii: Vec2,
    pub top: f32,
    /// How steep the land rises from the water.
    pub slope: f32,
}
/// The beach goes on under water with this slope.
pub const ISLE_FALL: f32 = 0.25;
pub const LIGHTHOUSE: Isle = Isle { at: v(1090.0, -640.0), radii: v(46.0, 40.0), top: 2.6, slope: 0.3 };
pub const MANOR: Isle = Isle { at: v(1060.0, 760.0), radii: v(80.0, 62.0), top: 1.6, slope: 0.17 };
pub const BARE: Isle = Isle { at: v(830.0, -800.0), radii: v(44.0, 34.0), top: 0.9, slope: 0.17 };
pub const ISLES: [Isle; 3] = [LIGHTHOUSE, MANOR, BARE];
impl Isle {
    /// 0 in the middle, 1 where the still water begins.
    pub fn ring(&self, p: Vec2) -> f32 {
        ((p - self.at) / self.radii).length()
    }
    /// About how many metres inland; below 0 out in the water.
    pub fn inland(&self, p: Vec2) -> f32 {
        (1.0 - self.ring(p)) * self.radii.min_element()
    }
    pub fn height(&self, p: Vec2) -> f32 {
        let s = self.inland(p);
        SEA + if s > 0.0 { (self.slope * s).min(self.top - SEA) } else { ISLE_FALL * s }
    }
    /// The place at `ring` on the way from the middle to `p`.
    pub fn at_ring(&self, p: Vec2, ring: f32) -> Vec2 {
        let now = self.ring(p);
        if now < 1e-4 { self.at + Vec2::NEG_X * self.radii.x * ring } else { self.at + (p - self.at) * (ring / now) }
    }
}

/// How far out on the bay between the towns this is: 0 at either quay, 1 with nothing but water around.
pub fn offing(x: f32) -> f32 {
    ((x - 700.0) / 200.0).min((COAST.low.x - 40.0 - x) / 200.0).clamp(0.0, 1.0)
}

/// Land for a second town: a rectangle with round corners and a beach all round, as high as the streets.
#[derive(Clone, Copy, Debug)]
pub struct Coast {
    /// Where the still water begins, least and greatest corner.
    pub low: Vec2,
    pub high: Vec2,
    /// The radius of its corners.
    pub round: f32,
    /// How steep its beach rises from the water.
    pub slope: f32,
}
/// Across the bay from Port Wren.
pub const COAST: Coast = Coast { low: v(1900.0, -420.0), high: v(2760.0, 420.0), round: 120.0, slope: 0.16 };
/// Where the main streets of Larkhaven, the town on that coast, cross.
pub const LARKHAVEN: Vec2 = v(2304.0, 0.0);
/// The part of Larkhaven a place on its land lies in, by the names in `towns/larkhaven/layout.json`; None elsewhere.
pub fn larkhaven(p: Vec2) -> Option<&'static str> {
    (COAST.inland(p) > 0.0).then_some(match (p.x >= LARKHAVEN.x, p.y >= LARKHAVEN.y) {
        (true, true) => "Harrow Point",
        (false, true) => "Saltmarket",
        (false, false) => "Gannet Road",
        (true, false) => "Larkfield",
    })
}
impl Coast {
    /// The rectangle whose rim is everywhere `round` from the water.
    pub const fn core(&self) -> (Vec2, Vec2) {
        (v(self.low.x + self.round, self.low.y + self.round), v(self.high.x - self.round, self.high.y - self.round))
    }
    /// Metres inland; below 0 out in the water.
    pub fn inland(&self, p: Vec2) -> f32 {
        let (low, high) = self.core();
        let gap = p.distance(p.clamp(low, high));
        self.round + if gap > 0.0 { -gap } else { (p - low).min(high - p).min_element() }
    }
    pub fn height(&self, p: Vec2) -> f32 {
        let s = self.inland(p);
        if s > 0.0 { (SEA + self.slope * s).min(0.0) } else { SEA + ISLE_FALL * s }
    }
    /// So far inland its beach ends.
    pub fn brow(&self) -> f32 {
        -SEA / self.slope
    }
    /// The nearest place that lies at least so far inland, which may be out in the water too; no farther than `round`.
    pub fn within(&self, p: Vec2, inland: f32) -> Vec2 {
        if self.inland(p) >= inland {
            return p;
        }
        let (low, high) = self.core();
        let core = p.clamp(low, high);
        core + (p - core).normalize_or(Vec2::NEG_X) * (self.round - inland)
    }
    /// On it or in the water off its beach.
    pub fn near(&self, p: Vec2) -> bool {
        p.x > self.low.x - 60.0 && self.inland(p) > -60.0
    }
}

/// The highest ground of the islands and of the [`COAST`] at a place, under water too; far down where there is none near.
pub fn isle(p: Vec2) -> f32 {
    if p.x < 700.0 {
        return f32::MIN;
    }
    ISLES.iter().map(|i| i.height(p)).fold(COAST.height(p), f32::max)
}

/// The ground at a place of the wetland or the sea; `sea` is the bed as it would be without all this.
pub fn bed(p: Vec2, sea: f32) -> f32 {
    if marsh(p) {
        return lay(p);
    }
    let ground = sea.max(isle(p));
    // The channel goes on a little way outside the gap.
    if p.x > MARSH.1.x && p.x < 720.0 && p.y > MOUTH.0 - 20.0 && p.y < MOUTH.1 + 20.0 { ground.min(dug(p)) } else { ground }
}

/// The nearest shore of each island and of the [`COAST`] within `reach`; the place itself on land.
pub fn shores(p: Vec2, reach: f32) -> impl Iterator<Item = Vec2> {
    let shore = move |i: &Isle| if i.ring(p) <= 1.0 { p } else { i.at_ring(p, 1.0) };
    ISLES.iter().map(shore).chain([COAST.within(p, 0.0)]).filter(move |q| q.distance_squared(p) < reach * reach)
}

// ---- what is built on piles ---------------------------------------------------------------------------------------------

/// A landing stage of the ferries: its middle, and the way from there to the boat beside it, along x or z.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    pub at: Vec2,
    pub out: Vec2,
}
impl Stage {
    /// Half its size: a boat lies along the long side.
    pub fn half(&self) -> Vec2 {
        self.out.abs() * STAGE_HALF.x + self.out.perp().abs() * STAGE_HALF.y
    }
}
const fn stage(x: f32, z: f32, out: Vec2) -> Stage {
    Stage { at: v(x, z), out }
}
/// The three of the ferry round the bay, from north to south, and the two of the one across it, from the mole to the [`COAST`]. The
/// ferry's crate builds them, and boats and swimmers must know them too.
pub const STAGES: [Stage; 5] = [
    stage(653.2, 55.0, Vec2::X),
    stage(653.2, 415.0, Vec2::X),
    stage(660.4, 634.0, Vec2::X),
    stage(700.5, -150.0, Vec2::Y),
    stage(1870.0, 0.0, Vec2::Y),
];
/// Half a stage across and along.
pub const STAGE_HALF: Vec2 = Vec2::new(1.3, 3.5);
pub const STAGE_TOP: f32 = -1.45;

/// Boards one can walk on. Below them it is closed down into the mud, for swimmers and boats.
#[derive(Clone, Copy, Debug)]
pub struct Pier {
    pub low: Vec3,
    pub high: Vec3,
    /// How much lower the top is at the end towards +x.
    pub drop: f32,
}
impl Pier {
    pub fn over(&self, p: Vec2, margin: f32) -> bool {
        p.x > self.low.x - margin && p.x < self.high.x + margin && p.y > self.low.z - margin && p.y < self.high.z + margin
    }
    pub fn top(&self, x: f32) -> f32 {
        self.high.y - self.drop * ((x - self.low.x) / (self.high.x - self.low.x)).clamp(0.0, 1.0)
    }
}
const fn pier(x0: f32, z0: f32, x1: f32, z1: f32, top: f32, drop: f32) -> Pier {
    Pier { low: Vec3::new(x0, SEA - 0.5, z0), high: Vec3::new(x1, top, z1), drop }
}
/// The village stands so high, its landing stages so low that a swimmer gets up, and the boardwalk between.
pub const DECK: f32 = -0.9;
pub const STAGE: f32 = SEA + 0.6;
pub const WALK: f32 = -1.2;
/// The first eleven are the village, then the boardwalk, then the docks of the islands, and the last two lead to the ferry across the
/// bay: down from the end of the mole, and from the beach of the coast over there.
pub const PIERS: [Pier; 21] = [
    pier(222.0, -817.0, 229.0, -813.0, 0.0, -DECK),
    pier(229.0, -818.0, 312.0, -812.0, DECK, 0.0),
    // Under the bait shop and the bar, and three houses.
    pier(236.0, -812.0, 251.0, -800.0, DECK, 0.0),
    pier(256.0, -812.0, 275.0, -798.0, DECK, 0.0),
    pier(282.0, -812.0, 293.0, -802.0, DECK, 0.0),
    pier(301.0, -812.0, 312.0, -802.0, DECK, 0.0),
    pier(296.0, -828.0, 307.0, -818.0, DECK, 0.0),
    // Two landing stages with a step.
    pier(240.0, -819.2, 243.0, -818.0, -1.15, 0.0),
    pier(240.0, -838.0, 243.0, -819.2, STAGE, 0.0),
    pier(276.0, -819.2, 279.0, -818.0, -1.15, 0.0),
    pier(276.0, -836.0, 279.0, -819.2, STAGE, 0.0),
    // The boardwalk.
    pier(218.0, -757.2, 228.0, -754.8, 0.0, -WALK),
    pier(228.0, -757.2, 264.4, -754.8, WALK, 0.0),
    pier(262.0, -754.8, 264.4, -732.0, WALK, 0.0),
    pier(264.4, -734.4, 318.0, -732.0, WALK, 0.0),
    pier(318.0, -738.0, 328.0, -729.0, WALK, 0.0),
    // The lighthouse's dock, the rich man's and its head.
    pier(1020.0, -641.5, 1046.5, -638.5, STAGE, 0.0),
    pier(946.0, 758.0, 986.0, 761.0, STAGE, 0.0),
    pier(942.0, 748.0, 946.0, 771.0, STAGE, 0.0),
    pier(645.0, -151.3, 697.0, -148.7, 0.62, 0.62 - STAGE_TOP),
    pier(1873.5, -1.3, 1905.0, 1.3, STAGE_TOP, 0.0),
];

/// The piers somebody at a place could touch. It costs nothing in the city.
pub fn piers(p: Vec2) -> &'static [Pier] {
    static ALL: [Pier; PIERS.len()] = PIERS;
    if p.x > 200.0 && p.y < -690.0 || p.x > 900.0 || p.x > 580.0 && (p.y + 150.0).abs() < 65.0 { &ALL } else { &[] }
}

// ---- who gets where -----------------------------------------------------------------------------------------------------

/// Whether somebody out here has to swim; `None` in and round the city, and in the open sea.
pub fn wet(p: Vec2) -> Option<bool> {
    let boards = piers(p).iter().any(|b| b.over(p, 0.0));
    if marsh(p) { Some(lay(p) < WADE - 0.2 && !boards) } else { (isle(p) > WADE || boards).then_some(false) }
}

/// Where a swimmer in the wetland or off an island can stand first.
pub fn shallow(p: Vec2) -> Option<Vec2> {
    if marsh(p) {
        let stands = |q: &Vec2| marsh(*q) && lay(*q) > WADE && !piers(*q).iter().any(|b| b.over(*q, 0.6));
        let round = |r: i32| (0..16).map(move |i| p + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * r as f32);
        return (0..48).find_map(|r| round(r).find(stands));
    }
    let off = (SEA - WADE) / ISLE_FALL;
    if COAST.inland(p) > -200.0 {
        return Some(COAST.within(p, -off));
    }
    let i = ISLES.iter().max_by(|a, b| a.inland(p).total_cmp(&b.inland(p)))?;
    (i.inland(p) > -200.0).then(|| i.at_ring(p, 1.0 + off / i.radii.min_element()))
}

/// Where a car in the wetland may be, nearest to `p`: on the road, the track, the knolls and the country's edge down to the water.
/// On the [`COAST`] everywhere down to the water. `None` elsewhere.
pub fn wheels(p: Vec2, radius: f32) -> Option<Vec2> {
    if COAST.near(p) {
        return Some(COAST.within(p, (TYRES - SEA) / COAST.slope + radius));
    }
    if !marsh(p) {
        return None;
    }
    let p = Vec2::new(p.x.min(MARSH.1.x - 1.0 - radius), p.y);
    let dry = |q: Vec2| !marsh(q) || lay(q) >= TYRES;
    if dry(p) {
        return Some(p);
    }
    let roads = [nearest_on(&ROAD, p), nearest_on(&TRACK, p)];
    let sides = [Vec2::new(MARSH.0.x, p.y), Vec2::new(MARSH.1.x - 1.0 - radius, p.y), Vec2::new(p.x, MARSH.0.y), Vec2::new(p.x, MARSH.1.y)];
    let edge = |core: Vec2| {
        // From dry land towards the water.
        let (mut good, mut bad) = (core, p);
        for _ in 0..9 {
            let middle = (good + bad) / 2.0;
            if dry(middle) { good = middle } else { bad = middle }
        }
        good
    };
    let cores = roads.into_iter().chain(sides).chain(KNOLLS.iter().map(|k| k.at)).filter(|c| dry(*c));
    cores.map(edge).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
}

/// What is left of a rectangle of open country (least and greatest x and z) without the wetland.
pub fn without_marsh([x0, z0, x1, z1]: [f32; 4]) -> impl Iterator<Item = [f32; 4]> {
    let [a, b, c, d] = HOLE;
    let whole = x0 >= c || x1 <= a || z0 >= d || z1 <= b;
    let (u, w) = (z0.max(b), z1.min(d));
    let parts = if whole {
        [[x0, z0, x1, z1], [0.0; 4], [0.0; 4], [0.0; 4]]
    } else {
        [[x0, z0, x1, b], [x0, d, x1, z1], [x0, u, a, w], [c, u, x1, w]]
    };
    parts.into_iter().filter(|r| r[2] > r[0] && r[3] > r[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every so many metres along a line.
    fn along(line: &[Vec2], step: f32) -> impl Iterator<Item = Vec2> {
        line.windows(2).flat_map(move |w| {
            let n = (w[0].distance(w[1]) / step).ceil() as i32;
            (0..=n).map(move |i| w[0].lerp(w[1], i as f32 / n as f32))
        })
    }

    #[test]
    fn the_road_and_the_track_are_level_and_dry_all_the_way() {
        for (line, half) in [(&ROAD[..], ROAD_HALF), (&TRACK[..], TRACK_HALF)] {
            for p in along(line, 2.0).filter(|p| marsh(*p)) {
                assert!(lay(p).abs() < 1e-4, "{p} lies at {}", lay(p));
                for i in 0..8 {
                    let q = p + Vec2::from_angle(i as f32 * 0.785) * (half - 0.1);
                    assert!(!marsh(q) || lay(q) > -0.05, "beside {p}: {}", lay(q));
                }
                assert_eq!(wheels(p, 1.0), Some(p));
            }
        }
    }

    #[test]
    fn the_coast_rises_from_the_water_to_the_height_of_streets() {
        let middle = (COAST.low + COAST.high) / 2.0;
        assert_eq!([COAST.height(middle), isle(middle), COAST.height(COAST.within(middle, 1.0))], [0.0; 3]);
        for i in 0..64 {
            let out = middle + Vec2::from_angle(i as f32 * 0.0982) * 900.0;
            for want in [-12.0, 0.0, 3.0, COAST.brow()] {
                let p = COAST.within(out, want);
                assert!((COAST.inland(p) - want).abs() < 0.01, "{p}");
                let next = COAST.within(out, want + 0.5);
                assert!((0.0..0.09f32.max(ISLE_FALL * 0.51)).contains(&(COAST.height(next) - COAST.height(p))), "a step at {p}");
            }
            let shore = COAST.within(out, 0.0);
            let off = COAST.within(out, -20.0);
            assert!(wet(off).is_none() || PIERS.iter().any(|b| b.over(off, 0.0)), "{off}");
            assert!((COAST.height(shore) - SEA).abs() < 1e-3 && wet(shore) == Some(false));
            // Cars stop dry, swimmers find the bottom, and both only here.
            let car = wheels(COAST.within(out, -30.0), 1.2).unwrap();
            assert!(COAST.height(car) >= TYRES, "{car}");
            assert!((COAST.height(shallow(COAST.within(out, -50.0)).unwrap()) - WADE).abs() < 0.01);
            assert_eq!(wheels(out + Vec2::X * -3000.0, 1.2).filter(|_| !marsh(out + Vec2::X * -3000.0)), None);
        }
        assert!(ISLES.iter().all(|i| COAST.inland(i.at) < -500.0) && COAST.inland(Vec2::new(700.0, 0.0)) < -1000.0);
    }

    #[test]
    fn boats_get_from_the_sea_to_the_village_the_camp_and_round() {
        for (line, _) in CHANNELS {
            for p in along(line, 3.0).filter(|p| marsh(*p)) {
                assert!(lay(p) < SEA - 1.5 && wet(p) == Some(true), "{p} lies at {}", lay(p));
                assert!(!PIERS.iter().any(|b| b.over(p, 2.5)), "boards across the channel at {p}");
            }
        }
        // The gap is as wide as the water, and closed beside it.
        let deep = |z: f32| lay(Vec2::new(MARSH.1.x, z));
        assert!(deep(-935.0) < SEA - 1.5 && deep(MOUTH.0) > -0.05 && deep(MOUTH.1) > -0.05);
        assert!(bed(Vec2::new(665.0, -935.0), -3.0) < SEA - 1.5 && bed(Vec2::new(665.0, -900.0), -3.0) == -3.0);
    }

    #[test]
    fn the_country_goes_over_into_the_wetland_without_a_step() {
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let (x, z) = (84.0 + 575.0 * t, -1000.0 + 300.0 * t);
            for p in [Vec2::new(x, -1000.0), Vec2::new(x, -700.0), Vec2::new(84.0, z)] {
                assert!(lay(p).abs() < 1e-4, "{p} lies at {}", lay(p));
            }
        }
        // Nowhere so steep that anybody falls.
        for i in 0..190 {
            for j in 0..99 {
                let p = Vec2::new(85.0 + 3.0 * i as f32, -999.0 + 3.0 * j as f32);
                let step = (lay(p + Vec2::X * 0.5) - lay(p)).abs().max((lay(p + Vec2::Y * 0.5) - lay(p)).abs());
                assert!(step < 0.36, "{step} at {p}");
            }
        }
    }

    #[test]
    fn a_car_stops_at_the_waters_edge_and_a_swimmer_finds_ground() {
        for i in 0..40 {
            for j in 0..20 {
                let p = Vec2::new(90.0 + 14.0 * i as f32, -990.0 + 14.0 * j as f32);
                let q = wheels(p, 1.2).unwrap();
                assert!(!marsh(q) || lay(q) >= TYRES, "a car at {q}");
                let s = shallow(p).unwrap();
                assert!(lay(s) > WADE && s.distance(p) < 40.0, "{p} to {s}");
            }
        }
        assert!(wheels(Vec2::new(0.0, -650.0), 1.0).is_none() && wheels(Vec2::new(700.0, -935.0), 1.0).is_none());
        // Off the road it stays beside the road.
        let q = wheels(Vec2::new(150.0, -770.0), 1.0).unwrap();
        assert!(q.distance(Vec2::new(150.0, -758.0)) < 6.0, "{q}");
    }

    #[test]
    fn the_piers_hang_together_and_meet_the_land() {
        // Each begins on the ground or on another one, no more than a step apart.
        for (i, b) in PIERS.iter().enumerate() {
            let corners = [(b.low.x, b.low.z), (b.high.x, b.low.z), (b.low.x, b.high.z), (b.high.x, b.high.z)];
            let middles =
                [(b.low.x, (b.low.z + b.high.z) / 2.0), (b.high.x, (b.low.z + b.high.z) / 2.0), ((b.low.x + b.high.x) / 2.0, b.high.z)];
            let joined = corners.into_iter().chain(middles).any(|(x, z)| {
                let (p, top) = (Vec2::new(x, z), b.top(x));
                let ground = if marsh(p) { lay(p) } else { isle(p) };
                let others = PIERS.iter().enumerate().filter(|(k, o)| *k != i && o.over(p, 0.05)).map(|(_, o)| o.top(x));
                // The mole is the water crate's.
                let mole = if p.x == 645.0 && (p.y + 150.0).abs() < 3.0 { 0.62 } else { f32::MIN };
                others.chain([ground, mole]).any(|y| (y - top).abs() < 0.3)
            });
            assert!(joined, "pier {i} leads nowhere");
            assert!(b.low.y < SEA - 0.4 && b.top(b.high.x) > SEA + 0.4);
        }
    }

    #[test]
    fn islands_rise_from_the_sea_and_nowhere_else() {
        for i in ISLES {
            assert!((isle(i.at) - i.top).abs() < 1e-4 && wet(i.at) == Some(false));
            let beach = i.at_ring(i.at + Vec2::new(3.0, 2.0), 1.0);
            assert!((isle(beach) - SEA).abs() < 1e-3);
            let out = i.at_ring(beach, 2.6);
            assert!(bed(out, -9.0) == -9.0 && wet(out).is_none(), "{out}");
            let s = shallow(i.at_ring(beach, 1.5)).unwrap();
            assert!((isle(s) - WADE).abs() < 0.01);
            assert!(shores(beach + (beach - i.at) * 0.5, 90.0).any(|q| q.distance(beach) < 0.1));
        }
        assert!(isle(Vec2::new(620.0, 0.0)) == f32::MIN && bed(Vec2::new(800.0, 0.0), -9.0) == -9.0);
    }

    #[test]
    fn the_hole_in_the_country_is_exactly_the_wetland() {
        let area = |r: [f32; 4]| (r[2] - r[0]) * (r[3] - r[1]);
        for r in
            [[0.0_f32, -800.0, 200.0, -600.0], [0.0, -1200.0, 661.0, -900.0], [100.0, -900.0, 300.0, -800.0], [-200.0, -900.0, 0.0, 0.0]]
        {
            let [a, b, c, d] = HOLE;
            let cut = (r[2].min(c) - r[0].max(a)).max(0.0) * (r[3].min(d) - r[1].max(b)).max(0.0);
            let left: f32 = without_marsh(r).map(area).sum();
            assert!((area(r) - cut - left).abs() < 0.5, "{r:?}: {left}");
        }
    }
}
