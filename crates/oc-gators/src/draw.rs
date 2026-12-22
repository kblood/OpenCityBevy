//! The picture: the animals, the nest and its young, what they hunt, birds that fly up, boards, and eyes in a lamp.

use crate::{
    mind::{Does, Gator},
    pack::{Dish, Flush, Meal, Models, Pack, young_at},
    places::Kind,
    tasks::in_lamp,
    wants::Mover,
};
use glam::{Affine3A, Quat, Vec3};
use oc_beasts::{
    Batch, Beast, Eye, Luck, Part, Pose,
    long::joint::{HEAD, JAW},
    luck::{ahead, flat, left, lift, yaw_of},
    nod,
};

/// The material's code for what shines by itself.
const GLOW: u8 = 13;
/// Lamps reach so far, and somebody on foot sees eyes from so near.
const LAMPS: f32 = 55.0;
const ON_FOOT: f32 = 13.0;

/// Who may see eyes shine, and from where.
pub struct Light<'a> {
    pub dark: bool,
    pub movers: &'a [Mover],
    pub on_foot: Option<Vec3>,
}

pub fn all(pack: &Pack, models: &Models, eye: &Eye, light: &Light, share: f32, batch: &mut Batch) {
    // The nearest first: if ever there is not enough room, the far ones wait.
    let mut near: [Option<(f32, usize)>; 32] = [None; 32];
    for (slot, (i, g)) in near.iter_mut().zip(pack.all.iter().enumerate()) {
        *slot = Some((g.beast.at.distance_squared(eye.at), i));
    }
    near.sort_unstable_by(|a, b| a.map_or(f32::MAX, |n| n.0).total_cmp(&b.map_or(f32::MAX, |n| n.0)));
    for (_, i) in near.into_iter().flatten() {
        one(&pack.all[i], models, eye, light, share, batch);
    }
    if let Some((at, ground)) = pack.nest {
        still(&models.nest, at, 0.4, eye, batch);
        for (i, y) in ground.iter().enumerate() {
            let (p, next) = (young_at(i, eye.time), young_at(i, eye.time + 0.2));
            let mut b = Beast::new(lift(flat(at) + p, *y), yaw_of(next - p), &mut Luck(i as u64));
            b.velocity = lift(next - p, 0.0) * 5.0;
            b.keep(0.2);
            b.phase = eye.time * 3.0 + i as f32;
            batch.draw(&models.hatchling, &b, eye);
        }
    }
    for b in &pack.boards {
        still(&models.board, b.at, b.yaw, eye, batch);
    }
    for f in &pack.flushes {
        flush(f, models, eye, batch);
    }
    if let Some(m) = &pack.meal {
        meal(m, models, eye, batch);
    }
}

fn still(model: &oc_beasts::Model, at: Vec3, yaw: f32, eye: &Eye, batch: &mut Batch) {
    let mut b = Beast::new(at, yaw, &mut Luck(1));
    (b.size, b.ground) = (1.0, None);
    batch.draw(model, &b, eye);
}

fn one(g: &Gator, models: &Models, eye: &Eye, light: &Light, share: f32, batch: &mut Batch) {
    // Under water nothing of it is seen, and the sea is not clear enough to guess.
    if g.hidden || g.in_water() && g.show < -0.2 {
        return;
    }
    let (model, eyes) = models.of(g);
    let mut b = g.beast.between(share);
    if g.part == crate::places::Part::Landlord {
        // His model has his own length.
        b.size *= crate::model::LENGTH / crate::model::GIANT;
    }
    let open = g.gape;
    let drawn = batch.draw_with(model, &b, eye, |t| {
        t.more(JAW, nod(0.62 * open));
        t.more(HEAD, nod(-0.38 * open));
    });
    if !drawn {
        return;
    }
    if matches!(g.does, Does::Taped | Does::Carried)
        && let Some(head) = batch.last().joint(HEAD).copied()
    {
        batch.part(&models.tape, &head);
    }
    if light.dark && g.does != Does::Dead && shines(g, light) {
        let far = g.beast.at.distance(eye.at);
        // As small as they are, a lamp finds them from far away: never less than a dot of the picture.
        let r = (0.014 + 0.0021 * far).min(0.1);
        let colour = if g.kind == Kind::Crocodile { 0xffc060 } else { 0xff5a2a };
        for e in eyes {
            let at = batch.last().point(model, HEAD, *e);
            glow(at, r, colour, batch);
        }
    }
}

/// Whether a lamp of the player's, or their own eyes near by, find its eyes.
pub fn shines(g: &Gator, light: &Light) -> bool {
    let at = g.beast.at;
    light.on_foot.is_some_and(|p| p.distance(at) < ON_FOOT)
        || light.movers.iter().any(|m| m.player && m.lamps && in_lamp(m.at, m.yaw, at, LAMPS))
}

fn glow(at: Vec3, r: f32, colour: u32, batch: &mut Batch) {
    let mut p = Part::default();
    p.bar([0.0, 0.0, -r], [r, r], [0.0, 0.0, r], [r, r], colour);
    for v in &mut p.verts {
        v.colour[3] = GLOW;
    }
    batch.part(&p, &Affine3A::from_rotation_translation(Quat::IDENTITY, at));
}

/// Three white birds up out of the reeds, and away from whoever is there.
fn flush(f: &Flush, models: &Models, eye: &Eye, batch: &mut Batch) {
    let t = f.since;
    for i in 0..3 {
        let late = t - 0.25 * i as f32;
        if late < 0.0 {
            continue;
        }
        let aside = left(f.away) * (i as f32 - 1.0);
        let way = (f.away + aside * 0.35).normalize_or(f.away);
        let along = way * (0.6 * late * late).min(5.5 * late) + aside * 1.2;
        let mut b = Beast::new(f.at + lift(along, 0.4 + 1.9 * late), yaw_of(way), &mut Luck(i as u64));
        b.put(Pose::Fly);
        b.velocity = lift(way * 5.0, 1.9);
        (b.phase, b.pitch, b.ground) = (late * 17.0 + i as f32, 0.35, None);
        batch.draw(&models.egret, &b, eye);
    }
}

fn meal(m: &Meal, models: &Models, eye: &Eye, batch: &mut Batch) {
    let mut b = Beast::new(m.at, m.yaw, &mut Luck(9));
    (b.size, b.phase) = (1.0, 0.0);
    match (m.what, m.escaped) {
        // Of a fish one sees rings only, and those the water makes itself.
        (Dish::Fish, _) => return,
        (Dish::Duck, None) => {
            b.put(Pose::Float);
            b.at += lift(ahead(m.yaw + (eye.time * 0.3).sin()), 0.0) * 0.3 * (eye.time * 0.4).sin();
            b.ground = None;
            batch.draw(&models.duck, &b, eye);
        }
        (Dish::Duck, Some(t)) => {
            b.put(Pose::Fly);
            b.at += lift(ahead(m.yaw) * (t * t).min(9.0 * t), 0.3 + 2.2 * t);
            (b.phase, b.pitch, b.ground) = (t * 38.0, 0.3, None);
            batch.draw(&models.duck, &b, eye);
        }
        (Dish::Boar, None) => {
            b.put(Pose::Low);
            batch.draw(&models.boar, &b, eye);
        }
        (Dish::Boar, Some(t)) => {
            // It turns, and is among the reeds before the water is flat again.
            b.yaw += std::f32::consts::PI;
            b.at += lift(ahead(b.yaw), 0.0) * 6.5 * t;
            b.velocity = lift(ahead(b.yaw) * 6.5, 0.0);
            b.keep(0.2);
            b.phase = t * 16.0;
            if t < 1.6 {
                batch.draw(&models.boar, &b, eye);
            }
        }
    }
}
