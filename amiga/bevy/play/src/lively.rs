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
use oc_contract::{Clock, Effect, Fx};
use oc_traffic::wants::{Lamp, Signals};
use std::collections::HashMap;

#[derive(Resource)]
pub struct Lively {
    /// By the key the game gave them: the middle, and the box itself.
    boxes: HashMap<String, Vec<(Vec3, Mover)>>,
    effects: Effects,
    reciprocals: Reciprocals,
    low: bool,
}
impl Lively {
    pub fn new(low: bool) -> Lively {
        Lively { boxes: HashMap::new(), effects: Effects::new(if low { 24 } else { 64 }), reciprocals: Reciprocals::default(), low }
    }
}

/// Half its width, its height and half its depth in 1/256 metre, never less than one.
fn size(full: Vec3) -> [u16; 3] {
    [full.x * 128.0, full.y * 256.0, full.z * 128.0].map(|v| v.clamp(1.0, 65535.0) as u16)
}

/// The boxes that move or go away. All others are in the city file already.
pub fn boxes(
    picture: Res<Picture>,
    mut lively: ResMut<Lively>,
    mut economy: MessageReader<oc_economy::wants::Blocks>,
    mut hideouts: MessageReader<oc_hideouts::wants::Blocks>,
    mut army: MessageReader<oc_army::wants::Blocks>,
) {
    let moves = |key: &str| ["/shutter", "/safe", "/loot"].iter().any(|k| key.contains(k));
    let mover = |centre: Vec3, full: Vec3, yaw: f32, colour: u32| {
        let material = picture.city.nearest([(colour >> 16) as u8, (colour >> 8) as u8, colour as u8]);
        let foot = place(centre - Vec3::Y * full.y / 2.0);
        (centre, Mover { x: foot.x, z: foot.z, y: foot.y, yaw: turn(yaw), kind: BOX, material, size: size(full) })
    };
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
