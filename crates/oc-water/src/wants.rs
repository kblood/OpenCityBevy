//! What others take from here, and what they have to do so that the water opens. The first part is plain functions that replace
//! core's old ones; the second (with the `game` feature) is components and resources, each with a line on who writes and reads it.
//!
//! Two components come from the rules. [`Swimmer`] is on everybody who swims. Figures or core pose the body by it: feet at
//! `Body.at`, the body turned forward by `lean` about the chest 1.2 m up, arms and legs by `stroke` (0 to 1 is one stroke) and
//! `effort` (how wide). Combat holds weapons back and starts no blow while it is there, and no longer drowns anybody: that harm
//! comes from here as `Hurt`. [`Rider`] is on everybody seated in a boat, new each frame; core copies it to the figures' `Rides`.

use crate::{
    berths::BOATS,
    boat::{Boat, Model, Solid},
    deep::WRECKS,
    water::{
        EDGE, LAKE, LAKE_RADII, MOLE, NORTH, QUAY, SEA, SLABS, SOUTH, Sea, Slab, Stuff, bottom, bounds, flat, is_basin, push_out, slabs,
    },
};
use glam::{Quat, Vec2, Vec3};
use oc_city::{
    collide::{Kind, Obb, Shore},
    outland,
};
use std::{f32::consts::FRAC_PI_2, sync::Arc};

/// Whether a `Vehicle::model` is a boat. **Everybody who treats every `Vehicle` as a car** (damage, tyre sounds, skids, car
/// lamps, garages, parking, traffic, chases) leaves these alone.
pub fn is_boat(model: &str) -> bool {
    BOATS.contains(&model)
}

/// How far a walker steps up, and how tall they are: the same as in core.
const STEP_UP: f32 = 0.35;
const HEIGHT: f32 = 1.76;

/// A boat one can stand on. Its solids are the floor, the sides, the seats and the roof.
#[derive(Clone, Debug)]
pub struct Deck {
    pub at: Vec3,
    pub turned: Quat,
    pub yaw: f32,
    pub velocity: Vec3,
    pub turn: f32,
    /// Farthest corner from the middle.
    pub reach: f32,
    pub solids: Arc<[Solid]>,
}
impl Deck {
    pub fn of(boat: &Boat, m: &Model, solids: Arc<[Solid]>) -> Deck {
        let reach = m.half().x.hypot(m.half().z);
        Deck { at: boat.at, turned: boat.turned(), yaw: boat.yaw, velocity: boat.velocity, turn: boat.turn, reach, solids }
    }

    /// To the side and ahead of the boat's middle.
    fn local(&self, p: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        let d = p - flat(self.at);
        Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
    }

    /// The height of a solid's top or underside over a place.
    fn level(&self, q: Vec2, y: f32) -> f32 {
        self.at.y + (self.turned * Vec3::new(q.x, y, q.y)).y
    }

    fn top(&self, p: Vec2, reach: f32, margin: f32) -> Option<f32> {
        if p.distance_squared(flat(self.at)) > (self.reach + margin).powi(2) {
            return None;
        }
        let q = self.local(p);
        let over = |s: &&Solid| (q.x - s.at.x).abs() < s.half.x + margin && (q.y - s.at.z).abs() < s.half.z + margin;
        self.solids.iter().filter(over).map(|s| self.level(q, s.at.y + s.half.y)).filter(|y| *y <= reach).max_by(f32::total_cmp)
    }

    fn holds(&self, p: Vec3, margin: f32) -> bool {
        let q = self.local(flat(p));
        self.solids.iter().any(|s| {
            let level = self.level(q, s.at.y);
            (q.x - s.at.x).abs() < s.half.x + margin && (q.y - s.at.z).abs() < s.half.z + margin && (p.y - level).abs() < s.half.y + margin
        })
    }

    fn push(&self, mut p: Vec2, radius: f32, low: f32, high: f32) -> Vec2 {
        if p.distance_squared(flat(self.at)) > (self.reach + radius).powi(2) {
            return p;
        }
        let (sin, cos) = self.yaw.sin_cos();
        for s in self.solids.iter() {
            let q = self.local(p);
            if self.level(q, s.at.y + s.half.y) <= low || self.level(q, s.at.y - s.half.y) >= high {
                continue;
            }
            let d = q - Vec2::new(s.at.x, s.at.z);
            let over = Vec2::new(s.half.x, s.half.z) + radius - d.abs();
            if over.x > 0.0 && over.y > 0.0 {
                let by = if over.x < over.y { Vec2::new(over.x.copysign(d.x), 0.0) } else { Vec2::new(0.0, over.y.copysign(d.y)) };
                p += Vec2::new(by.x * cos + by.y * sin, by.y * cos - by.x * sin);
            }
        }
        p
    }
}

/// The ground and the walls of the shore, the jetties and the boats. **Written here** every frame in `Phase::Move`; **core**
/// asks it wherever it moves somebody or something on the ground.
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[derive(Clone, Debug, Default)]
pub struct Footing {
    pub sea: Sea,
    pub decks: Vec<Deck>,
}
impl Footing {
    /// Replaces the bare answer of `World::ground(p, reach, margin)`, which is passed in as `street`: over the basin the ground
    /// lies deeper than the street, and jetties and boats stand in it.
    pub fn ground(&self, street: f32, p: Vec2, reach: f32, margin: f32) -> f32 {
        let floor = if is_basin(p) && street == 0.0 { bottom(p) } else { street };
        let slabs = slabs(p).filter(|s| s.over(p, margin)).map(|s| s.top(p.x)).filter(|y| *y <= reach);
        let decks = self.decks.iter().filter_map(|d| d.top(p, reach, margin));
        slabs.chain(decks).fold(floor, f32::max)
    }

    /// Replaces `stay_in_world` for people: the map's edge, and the walls that are not in the city's solids. `feet` is their
    /// height; who stands on the quay walks over its wall and falls in.
    pub fn keep(&self, p: Vec2, radius: f32, feet: f32) -> Vec2 {
        let (low, high) = (feet + STEP_UP, feet + HEIGHT);
        let (p, _) = push_out(bounds(p, radius), radius, low, high);
        self.decks.iter().fold(p, |p, d| d.push(p, radius, low, high))
    }

    /// The boat's movement under somebody who stands on its deck: add it to theirs.
    pub fn carries(&self, feet: Vec3) -> Vec2 {
        let on = |d: &&Deck| d.top(flat(feet), feet.y + 0.12, 0.0).is_some_and(|y| feet.y - y < 0.12);
        self.decks.iter().find(on).map_or(Vec2::ZERO, |d| {
            let r = flat(feet) - flat(d.at);
            flat(d.velocity) + Vec2::new(r.y, -r.x) * d.turn
        })
    }

    /// How far one sees from a head to a camera before a boat is in the way.
    pub fn sight(&self, from: Vec3, to: Vec3) -> f32 {
        const PIECE: f32 = 0.15;
        let far = from.distance(to);
        let near: Vec<&Deck> = self.decks.iter().filter(|d| d.at.distance(from) < d.reach + far + 1.0).collect();
        let blocked = |t: f32| near.iter().any(|d| d.holds(from.lerp(to, t / far), 0.18));
        if near.is_empty() || blocked(0.0) {
            return far;
        }
        (1..=(far / PIECE) as usize).map(|i| i as f32 * PIECE).find(|t| blocked(*t)).map_or(far, |t| t - PIECE)
    }

    /// The height of the water, waves and all, for a person at `at` who is in it or will be when they come down: nothing to stand
    /// on is between. `street` is as for [`Footing::ground`].
    pub fn afloat(&self, street: f32, at: Vec3) -> Option<f32> {
        let p = flat(at);
        let surface = self.sea.surface(p)?.height;
        let floor = self.ground(street, p, at.y + STEP_UP, 0.0);
        (floor < surface - 0.5 && at.y < surface + 12.0).then_some(surface)
    }

    /// Where a lifeless body that lies on the water is `dt` later, and how it moves. Quays, jetties and boats stop it, and it
    /// strands where the water gets shallow. `None` out of the water.
    pub fn float(&self, at: Vec3, dt: f32) -> Option<(Vec3, Vec3)> {
        const LIES: f32 = 0.22;
        const GIRTH: f32 = 0.45;
        let p = flat(at);
        let s = self.sea.surface(p).filter(|s| s.height - bottom(p) > 0.5 && at.y < s.height + 0.6)?;
        let to = self.keep(p - s.slope * 0.6 * dt, GIRTH, at.y);
        let to = if self.sea.surface(to).is_some_and(|s| s.height - bottom(to) > 0.5) { to } else { p };
        let y = at.y + (s.height - LIES - at.y) * (1.0 - (-4.0 * dt).exp());
        let way = if dt > 0.0 { (to - p) / dt } else { Vec2::ZERO };
        Some((Vec3::new(to.x, y, to.y), Vec3::new(way.x, 0.0, way.y).clamp_length_max(2.0)))
    }

    /// Water over the feet, in metres. `swim::wading` of it is a factor for the speed on foot; beyond `swim::SWIMS` they swim.
    pub fn wet(&self, feet: Vec3) -> f32 {
        self.sea.surface(flat(feet)).map_or(0.0, |s| (s.height - feet.y).max(0.0))
    }
}

/// Replaces `stay_in_world` for cars and bikes: all the land, the headlands too, and the beach as far as the water's edge.
pub fn keep_car(p: Vec2, radius: f32) -> Vec2 {
    if let Some(p) = outland::wheels(p, radius) {
        return p;
    }
    let mut p = bounds(p, radius);
    let east = p.x - (QUAY - radius);
    if east > 0.0 {
        let (a, b) = (NORTH + radius, MOLE - 3.0 - radius);
        let sand = Vec2::new(p.x.min(QUAY + 37.0), p.y.clamp(a, b));
        // How far it is over the edge of the nearer headland.
        let over = if p.y > 0.0 { SOUTH + radius - p.y } else { p.y - NORTH + radius };
        let upon = Vec2::new(p.x.min(EDGE - 1.0 - radius), if p.y > 0.0 { p.y.max(SOUTH + radius) } else { p.y.min(NORTH - radius) });
        p = if over <= 0.0 || over < radius && over < east {
            upon
        } else if (a..b).contains(&p.y) || east > 2.0 * radius && (a - 4.0..b + 4.0).contains(&p.y) {
            // On the beach already: along the mole and the headland's wall.
            sand
        } else {
            Vec2::new(QUAY - radius, p.y)
        };
    }
    // The lake stays closed for wheels.
    let rim = LAKE_RADII + radius;
    let out = (p - LAKE) / rim;
    if out.length() < 1.0 { LAKE + out.normalize_or(Vec2::NEG_Y) * rim } else { p }
}

/// For `oc_city::collide::World::shore`.
pub const SHORE: Shore = Shore { bed: bottom, wheels: keep_car };

/// What stands in the water and holds the land, for the city's solids: shots, cameras and falling people meet it there.
pub fn solids() -> Vec<Obb> {
    let slab = |s: &Slab| {
        let (size, middle) = (s.high - s.low, (s.low + s.high) / 2.0);
        if s.drop == 0.0 {
            return Obb::new(middle, size, 0.0, 0.0, Kind::Solid);
        }
        // A gangway: a thin floor that goes down towards +x.
        const THICK: f32 = 0.15;
        let pitch = (s.drop / size.x).atan();
        let up = Vec3::new(pitch.sin(), pitch.cos(), 0.0);
        let top = Vec3::new(middle.x, s.high.y - s.drop / 2.0, middle.z);
        Obb::new(top - up * THICK / 2.0, Vec3::new(size.z, THICK, size.x / pitch.cos()), FRAC_PI_2, pitch, Kind::Floor)
    };
    // The faces of the quay and the two headlands, a metre thick; their tops stay under the pavement.
    const FACES: [[f32; 4]; 6] = [
        [QUAY - 1.0, MOLE, QUAY, SOUTH + 1.0],
        [QUAY, SOUTH, EDGE, SOUTH + 1.0],
        [EDGE - 1.0, SOUTH, EDGE, 1050.0],
        [QUAY, NORTH - 1.0, EDGE, NORTH],
        [EDGE - 1.0, -1050.0, EDGE, outland::MOUTH.0],
        [EDGE - 1.0, outland::MOUTH.1, EDGE, NORTH],
    ];
    let face = |[x0, z0, x1, z1]: [f32; 4]| {
        let (low, high) = (Vec3::new(x0, SEA - 6.0, z0), Vec3::new(x1, -0.05, z1));
        Obb::new((low + high) / 2.0, high - low, 0.0, 0.0, Kind::Solid)
    };
    let wrecks = WRECKS.iter().flat_map(|w| {
        w.solids().map(move |h| {
            let (size, middle) = (Vec3::new(h.half.x, (h.high - h.low) / 2.0, h.half.y) * 2.0, (h.low + h.high) / 2.0);
            Obb::new(Vec3::new(h.at.x, middle, h.at.y), size, w.yaw, 0.0, Kind::Solid)
        })
    });
    let piers = outland::PIERS.map(|b| Slab { low: b.low, high: b.high, drop: b.drop, stuff: Stuff::Wood });
    SLABS.iter().chain(&piers).map(slab).chain(FACES.map(face)).chain(wrecks).collect()
}

#[cfg(feature = "game")]
pub use game::*;

#[cfg(feature = "game")]
mod game {
    pub use crate::{boat::Rider, pilot::Sail, swim::Swimmer};
    use bevy::prelude::*;

    /// On a boat for the public: its skipper takes nobody along whom the police are after. **Whoever sails it writes it.**
    #[derive(Component, Clone, Copy, Debug, Default)]
    pub struct Lawful;

    /// On everybody in deep water or falling into it, swimming, limp or dead, until they are out or seated. **Written here** in
    /// `Phase::Move`; **core** copies it to the figures' `Afloat`, with `way` and `stroke` of [`Swimmer`] and the `land` of
    /// `Swimmer::climbs`. The dead have no `Swimmer`; their `Body` is moved here too, along [`super::Footing::float`].
    #[derive(Component, Clone, Copy, Debug, PartialEq)]
    pub struct Floats {
        /// Height of the water there, waves and all.
        pub surface: f32,
    }

    /// On whoever goes for a swim of their own will: in the water they follow their `Walk`, like the people of a story, instead of
    /// making for the nearest way out. **Anyone** adds it.
    #[derive(Component, Clone, Copy, Debug, Default)]
    pub struct Bather;

    /// For the HUD: bars beside health while something is `Some`. **Written here** in `Phase::React`, read by the **HUD**.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct Gauges {
        /// 0 to 1, while under water or getting the breath back.
        pub breath: Option<f32>,
        /// The seconds of air left and the metres to the surface, while under water with something to breathe from.
        pub diver: Option<(u16, u16)>,
        /// 0 to 1, while swimming.
        pub strength: Option<f32>,
        pub boat: Option<BoatGauge>,
        /// While the player steers a boat with an echo sounder.
        pub echo: Option<EchoGauge>,
    }
    /// Metres of water under the boat; and how far off the nearest thing on the bed is, and on which side.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct EchoGauge {
        pub deep: u16,
        pub far: Option<(u16, &'static str)>,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct BoatGauge {
        /// Metres a second, backwards below 0.
        pub speed: f32,
        /// 1 whole, 0 wrecked.
        pub shape: f32,
        /// Water inside, 0 to 1.
        pub flood: f32,
        /// How far the sheet is taken in, for sailing boats.
        pub sheet: Option<f32>,
    }

    /// Loops for the **sound** crate: the same fields as its `Hum`, on boats with somebody at the helm. **Written here**; **core**
    /// copies it to `Hum` and removes that when this goes.
    #[derive(Component, Clone, Copy, Debug, PartialEq)]
    pub struct Drone {
        pub sound: &'static str,
        pub volume: f32,
        pub pitch: f32,
    }

    /// The light of the day for this crate's material: the rows of `struct Look` as **core** gives them to its own material
    /// (`look.rows` of the retro shader) but before
    /// [`Murk::dim`], written in `Phase::Show` before
    /// `plugin::Water::Drawn`. Until then it is noon.
    #[derive(Resource, Clone, Copy, Debug)]
    pub struct Shine {
        pub rows: [Vec4; LOOK],
    }
    pub const LOOK: usize = 28;
    impl Default for Shine {
        fn default() -> Shine {
            let mut rows = [Vec4::ZERO; LOOK];
            let sun = Vec3::new(0.52, 0.80, 0.42).normalize();
            rows[0] = sun.extend(1.0);
            rows[1] = Vec4::new(0.62, 0.56, 0.44, 0.0);
            rows[2] = Vec4::new(0.56, 0.62, 0.70, 0.0);
            rows[3] = Vec4::new(0.36, 0.34, 0.32, 1.0);
            rows[4] = Vec4::new(0.72, 0.80, 0.86, 900.0);
            rows[5] = Vec4::new(0.32, 0.52, 0.78, 250.0);
            rows[6] = Vec4::new(640.0, 360.0, 0.0, 200.0);
            rows[9] = sun.extend(1.0);
            rows[12] = Vec4::new(0.95, 0.95, 0.96, 0.35);
            rows[13] = Vec4::new(0.62, 0.66, 0.72, 0.4);
            Shine { rows }
        }
    }

    /// The shadows of people, animals and cars, for the sand, the jetties and the decks: the list that the city's shader has at its
    /// binding 9. **Written by core** in `PostUpdate` before `plugin::Water::Shaded`. All 0 is none.
    #[derive(Resource, Clone, Copy, Debug)]
    pub struct Shades(pub [UVec4; SHADE_LIST]);
    pub const SHADE_LIST: usize = 176;
    impl Default for Shades {
        fn default() -> Shades {
            Shades([UVec4::ZERO; SHADE_LIST])
        }
    }

    /// The player has learnt to hold their breath for twice as long. **Core** copies it from whoever teaches it.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Lungs(pub bool);

    /// The boat whose own wheel, bar, stick or tiller is not drawn, because the player looks out of it and has one before their eyes that
    /// is. **Core** writes it, before `Phase::Show`.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct OwnHelm(pub Option<Entity>);

    /// Whether a boat's lanterns burn: the key turns round what the dark decides for the player, others light them when somebody is at
    /// the helm. **Core** asks it for the light ahead of the bow.
    pub fn lanterns_burn(vehicle: &oc_contract::Vehicle, own: bool, dark: bool) -> bool {
        if own { vehicle.lights != dark } else { dark && (vehicle.lights || vehicle.seats[0].is_some()) }
    }

    /// The camera is under water. **Written here** just before `Phase::Show`, also in a pause; **core** calls [`Murk::dim`] on its
    /// look before it gives it to its materials, so that quay walls and boats fade in the same green, and lays `sound` over the
    /// sounds if it likes.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct Murk {
        /// Metres under the surface; `None` in the air.
        pub deep: Option<f32>,
        /// The player's lamp under water: where it is, and the way it points. It shines when it is dark there.
        pub lamp: Option<(Vec3, Vec3)>,
        /// From 0 to 1 as the player's last air goes: it gets darker round them.
        pub want: f32,
        /// From 0 to 1 as a gale stirs up the sand: one sees less far, most of all near the surface.
        pub stirred: f32,
    }
    /// As far as one sees at noon just under the surface.
    pub const CLEAR: f32 = 34.0;
    impl Murk {
        pub fn dim(&self, rows: &mut [Vec4; LOOK]) {
            let Some(deep) = self.deep else { return };
            let day = 1.0 - 0.85 * rows[1].w;
            let faint = 1.0 - 0.45 * self.want;
            // A little of the day gets down to the deepest places, or one would see nothing but the lamp's spot.
            let light = day * (0.12 + 0.88 * (-deep * 0.075).exp()) * faint;
            let colour = Vec3::new(0.12, 0.40, 0.42) * light + Vec3::new(0.01, 0.03, 0.04);
            // Colour and end, colour and start.
            let clear = 1.0 - 0.45 * self.stirred.clamp(0.0, 1.0) * (-deep * 0.06).exp();
            rows[4] = colour.extend((CLEAR - 8.0 * (1.0 - light)) * (1.0 - 0.35 * self.want) * clear);
            rows[5] = colour.extend(2.0);
            // The warm and cool haze of a low sun is above the water.
            rows[11].w = 0.0;
            rows[0].w *= (-deep * 0.10).exp() * 0.85 * faint;
            for row in &mut rows[1..4] {
                let w = row.w;
                *row = (row.truncate() * Vec3::new(0.68, 1.1, 1.12) * (0.65 + 0.35 * light) * faint).extend(w);
            }
            if let Some((at, way)) = self.lamp {
                let dark = ((0.55 - light) / 0.35).clamp(0.0, 1.0);
                rows[7] = at.extend(0.5 * dark);
                // The last number is not the lamp's: it says how much the picture may cost.
                rows[8] = way.extend(rows[8].w);
            }
        }
    }
}

/// The player asks for the locker of their own boat. **Core answers** with the page of what they keep in the boots of their cars.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct AskLocker;
