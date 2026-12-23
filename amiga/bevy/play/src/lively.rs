//! What comes and goes beside cars and people: shutters, barriers, loot, the lamps of the signals, and short effects.

use crate::{
    draw::Picture,
    gather::{fixed, place, turn},
};
use bevy::prelude::*;
use oc_amiga_render::{
    city::Mover,
    effects::{Burst, Effects},
    fixed::Reciprocals,
    models::{BOX, FLAME, GREEN_LAMP, RED_LAMP},
};
use oc_city::outland::{LIGHTHOUSE, MANOR, SEA};
use oc_citylife::{
    shapes::{Form, Part},
    wants::{Built, Gear, Thing},
    wheel,
};
use oc_contract::{Clock, Effect, Fx, View};
use oc_traffic::wants::{Lamp, Signals};
use std::collections::HashMap;

#[derive(Resource)]
pub struct Lively {
    /// By the key the game gave them: the middle, and the box itself.
    boxes: HashMap<String, Vec<(Vec3, Mover)>>,
    /// The islands past the edge of the city file, and what is built on them.
    beyond: Vec<(Vec3, Mover)>,
    /// The cabins of the big wheel and the lamps on its spokes.
    wheel: Vec<(Vec3, Mover)>,
    effects: Effects,
    reciprocals: Reciprocals,
    low: bool,
}
impl Lively {
    pub fn new(low: bool) -> Lively {
        Lively {
            boxes: HashMap::new(),
            beyond: Vec::new(),
            wheel: Vec::new(),
            effects: Effects::new(if low { 24 } else { 64 }),
            reciprocals: Reciprocals::default(),
            low,
        }
    }
    /// The middle and the half sides of every box that is there now, as if none were turned.
    #[cfg(feature = "spans")]
    pub fn all(&self) -> impl Iterator<Item = (Vec3, Vec3)> {
        self.boxes
            .values()
            .flatten()
            .chain(&self.beyond)
            .map(|(at, m)| (*at, Vec3::from(m.size.map(|n| n as f32 / 256.0)) * Vec3::new(1.0, 0.5, 1.0)))
    }
}

/// Half its width, its height and half its depth in 1/256 metre, never less than one.
fn size(full: Vec3) -> [u16; 3] {
    [full.x * 128.0, full.y * 256.0, full.z * 128.0].map(|v| v.clamp(1.0, 65535.0) as u16)
}

/// What is set up for some hours, such as the stalls of the market, as upright boxes: what stands in the way, and of the rest what
/// is large or long. The middle and the size, or none for a small thing.
fn stands(p: &Part) -> Option<(Vec3, Vec3)> {
    let mut sides = p.size.to_array();
    sides.sort_by(f32::total_cmp);
    if p.size.y < 0.04 || !(p.solid || sides[1] >= 0.5 || sides[2] >= 1.4) {
        return None;
    }
    Some(match p.form {
        Form::Box => (p.at, p.size),
        // A parasol: the wide lower part of it.
        Form::Round if p.size.z < p.size.x * 0.5 => (p.at - Vec3::Y * p.size.y * 0.3, Vec3::new(p.size.x, p.size.y * 0.4, p.size.x) * 0.9),
        Form::Round => (p.at, Vec3::new(p.size.x, p.size.y, p.size.x)),
    })
}

/// The city file ends here, to all sides.
const EDGE: f32 = 1013.0;

/// Two islands lie across that edge: their land as strips, and on it what stands in the way or is large.
fn beyond(mover: impl Fn(Vec3, Vec3, f32, u32) -> (Vec3, Mover)) -> Vec<(Vec3, Mover)> {
    const STRIPS: i32 = 6;
    const STEPS: i32 = 4;
    // The sea goes on there.
    const SEAS: f32 = 108.0;
    let sea = |i: i32| Vec3::new(EDGE + SEAS * ((i % 6) as f32 + 0.5), SEA - 0.55, SEAS * ((i / 6) as f32 - 10.0));
    let mut out: Vec<_> = (0..126).map(|i| mover(sea(i), Vec3::new(SEAS, 1.0, SEAS), 0.0, 0x3a6a7a)).collect();
    for (isle, step) in [LIGHTHOUSE, MANOR].iter().flat_map(|i| (0..STEPS).map(move |s| (i, s))) {
        // From the shore up to where the land is level.
        let level = (isle.top - SEA) / isle.slope / isle.radii.min_element();
        let ring = 1.0 - level * step as f32 / (STEPS - 1) as f32;
        let top = SEA + isle.slope * (1.0 - ring) * isle.radii.min_element() + 0.05;
        let half = isle.radii * (ring + 0.03);
        let wide = half.x * 2.0 / STRIPS as f32;
        for i in 0..STRIPS {
            let x = (i as f32 + 0.5) * wide - half.x;
            let deep = half.y * 2.0 * (1.0 - (x / half.x).powi(2)).sqrt();
            let high = top - (SEA - 1.0);
            let colour = if step < 2 { 0xc9b88a } else { 0x7f9a58 };
            out.push(mover(Vec3::new(isle.at.x + x, top - high / 2.0, isle.at.y), Vec3::new(wide, high, deep), 0.0, colour));
        }
    }
    for b in oc_wilds::places::PLACES.iter().flat_map(|p| &p.shape.bricks) {
        let mut sides = b.size.to_array();
        sides.sort_by(f32::total_cmp);
        if b.at.x + b.size.x.max(b.size.z) / 2.0 > EDGE && b.at.y > SEA && (b.solid || b.seen && sides[1] >= 0.5) {
            out.push(mover(b.at, b.size, b.yaw, b.colour));
        }
    }
    out
}

/// The boxes that move or go away. All others are in the city file already.
pub fn boxes(
    picture: Res<Picture>,
    mut lively: ResMut<Lively>,
    mut economy: MessageReader<oc_economy::wants::Blocks>,
    mut hideouts: MessageReader<oc_hideouts::wants::Blocks>,
    mut army: MessageReader<oc_army::wants::Blocks>,
    built: Option<Res<Built>>,
) {
    let moves = |key: &str| ["/shutter", "/safe", "/loot"].iter().any(|k| key.contains(k));
    let mover = |centre: Vec3, full: Vec3, yaw: f32, colour: u32| {
        let material = picture.city.nearest([(colour >> 16) as u8, (colour >> 8) as u8, colour as u8]);
        let foot = place(centre - Vec3::Y * full.y / 2.0);
        (centre, Mover { x: foot.x, z: foot.z, y: foot.y, yaw: turn(yaw), kind: BOX, material, size: size(full) })
    };
    if lively.beyond.is_empty() {
        lively.beyond = beyond(mover);
    }
    let mut put = |key: &str, list: Vec<(Vec3, Mover)>| {
        if list.is_empty() {
            lively.boxes.remove(key);
        } else {
            lively.boxes.insert(key.into(), list);
        }
    };
    for m in economy.read().filter(|m| moves(&m.key)) {
        put(&m.key, m.blocks.iter().map(|b| mover(b.centre, b.size, b.yaw, b.colour)).collect());
    }
    for m in hideouts.read().filter(|m| moves(&m.key)) {
        put(&m.key, m.blocks.iter().map(|b| mover(b.centre, b.size, b.yaw, b.colour)).collect());
    }
    for m in army.read().filter(|m| moves(&m.key)) {
        put(&m.key, m.blocks.iter().map(|b| mover(b.centre, b.size, b.yaw, b.colour)).collect());
    }
    // The same places that always stand are in the city file.
    if let Some(built) = built.filter(|b| b.is_changed()) {
        for (set, up) in built.sets.iter().zip(&built.up).filter(|(s, _)| !s.always) {
            let parts = set.parts.iter().filter(|_| *up);
            put(set.key, parts.filter_map(|p| stands(p).map(|(at, size)| mover(at, size, p.yaw, p.colour))).collect());
        }
    }
}

/// What turns with the big wheel. Its rims and legs are in the city file.
pub fn wheel(picture: Res<Picture>, view: Res<View>, mut lively: ResMut<Lively>, things: Query<(&Thing, &Transform)>) {
    lively.wheel.clear();
    let off = (view.eye.x - wheel::FOOT.x).abs().max((view.eye.z - wheel::FOOT.y).abs());
    if off > 260.0 {
        return;
    }
    let paint = |c: [u8; 3]| picture.city.nearest(c);
    let (red, white, lamp) = (paint([200, 64, 46]), paint([240, 237, 228]), paint([255, 210, 74]));
    let mut put = |at: Vec3, full: Vec3, material: u8| {
        let foot = place(at - Vec3::Y * full.y / 2.0);
        lively.wheel.push((at, Mover { x: foot.x, z: foot.z, y: foot.y, yaw: 0, kind: BOX, material, size: size(full) }));
    };
    let hub = things.iter().find(|t| t.0.0 == Gear::Rim).map(|t| t.1.translation);
    for (_, at) in things.iter().filter(|t| t.0.0 == Gear::Cabin) {
        let at = at.translation;
        let rim = at + Vec3::Y * wheel::HANG;
        put(at + Vec3::Y * 0.3, Vec3::new(1.3, 0.8, 1.3), red);
        put(rim, Vec3::new(1.5, 0.24, 1.3), white);
        if let Some(hub) = hub.filter(|_| off < 110.0) {
            (1..5).for_each(|i| put(hub.lerp(rim, i as f32 / 5.0), Vec3::splat(0.3), lamp));
        }
    }
}

pub fn effects(mut lively: ResMut<Lively>, clock: Res<Clock>, mut news: MessageReader<Effect>) {
    lively.effects.step(fixed(clock.dt));
    for e in news.read() {
        let kind = match e.kind {
            Fx::Muzzle => Burst::Muzzle,
            Fx::Tracer => Burst::Tracer,
            Fx::Dust => Burst::Dust,
            Fx::Spark => Burst::Spark,
            Fx::Glass => Burst::Glass,
            Fx::Smoke => Burst::Smoke,
            Fx::Flame => Burst::Flame,
            Fx::Splash => Burst::Splash,
            Fx::Skid => Burst::Skid,
            Fx::Blast => Burst::Blast,
        };
        // A bare direction gets a usual length.
        let way = if e.kind == Fx::Tracer && e.way.length() <= 1.5 { e.way * 40.0 } else { e.way };
        lively.effects.burst(kind, place(e.at), place(way), fixed(e.size));
    }
}

/// Adds what is near enough to be seen.
pub fn gather(movers: &mut Vec<Mover>, lively: &Lively, signals: Option<&Signals>, eye: Vec3) {
    let near = |at: Vec3, reach: f32| (at.x - eye.x).abs().max((at.z - eye.z).abs()) < reach;
    let all = lively.boxes.values().flatten();
    movers.extend(all.filter(|(at, m)| near(*at, if m.size[0].max(m.size[2]) < 128 { 30.0 } else { 90.0 })).map(|(_, m)| *m));
    movers.extend(lively.wheel.iter().map(|(_, m)| *m));
    if eye.x > EDGE - 400.0 {
        let far = |m: &Mover| match m.size.iter().max() {
            Some(12800..) => 380.0,
            Some(768..) => 260.0,
            _ => 80.0,
        };
        movers.extend(lively.beyond.iter().filter(|(at, m)| near(*at, far(m))).map(|(_, m)| *m));
    }
    let reach = if lively.low { 60.0 } else { 110.0 };
    for head in signals.iter().flat_map(|s| &s.car_heads).filter(|h| near(h.at, reach)) {
        // Nobody sees a lamp from behind.
        if (eye.x - head.at.x) * head.face.x + (eye.z - head.at.z) * head.face.y < 0.0 {
            continue;
        }
        let (material, up) = match signals.map(|s| s.lamp(head)) {
            Some(Lamp::Red) | None => (RED_LAMP, 0.28),
            Some(Lamp::Amber) => (FLAME, 0.0),
            Some(Lamp::Green | Lamp::Left) => (GREEN_LAMP, -0.28),
        };
        let at = place(head.at + Vec3::new(head.face.x * 0.22, up - 0.12, head.face.y * 0.22));
        let yaw = turn(head.face.x.atan2(head.face.y));
        movers.push(Mover { x: at.x, z: at.z, y: at.y, yaw, kind: BOX, material, size: size(Vec3::new(0.26, 0.26, 0.06)) });
    }
    lively.effects.show(&lively.reciprocals, place(eye), movers);
}
