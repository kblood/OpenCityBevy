//! Butterflies, bees, dragonflies and fireflies. They have no memory: where one is follows from its flower, its number and the
//! time, so that they cost nothing where nobody looks.

use crate::{
    batch::{Batch, Eye, Shapes},
    creature::{Creature, Kind, Luck, Pose, ahead, flat, left, lift, luck_of, yaw_of},
    places::Places,
    wants::between,
};
use glam::{Vec2, Vec3};

/// At most so many are drawn at once.
pub const MOST: usize = 26;

/// So far from its home one flies at most.
pub fn strays(kind: Kind) -> f32 {
    if kind == Kind::Firefly { 7.1 } else { 3.5 }
}

#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub hour: f32,
    pub rain: f32,
    pub wind: f32,
    pub cold: bool,
}

/// Which insects are about, how near one has to be to see them, and how many there are at one place at most.
fn about(kind: Kind, air: &Air) -> Option<(f32, usize)> {
    if air.rain > 0.12 || air.cold || air.wind > 0.8 {
        return None;
    }
    let h = air.hour;
    match kind {
        Kind::Butterfly if between(h, 7.5, 18.5) => Some((26.0, 2)),
        Kind::Bee if between(h, 7.0, 19.0) => Some((14.0, 3)),
        Kind::Dragonfly if between(h, 8.0, 19.0) => Some((24.0, 2)),
        Kind::Firefly if between(h, 19.6, 1.5) => Some((44.0, 4)),
        _ => None,
    }
}

/// Where one of them is; `None` while a firefly is dark.
pub fn fly(kind: Kind, home: Vec3, number: usize, time: f32) -> Option<Creature> {
    let mut luck = luck_of(flat(home), 77 + number as u64 * 13 + kind as u64);
    let (a, b, c) = (luck.between(0.0, 40.0), luck.between(0.7, 1.3), luck.between(0.2, 1.0));
    let t = time * b + a;
    let place = |t: f32| {
        let wander =
            |f: f32| Vec2::new((t * f).sin() + 0.5 * (t * f * 2.7 + c).sin(), (t * f * 0.83 + a).cos() + 0.5 * (t * f * 1.9).sin());
        match kind {
            Kind::Butterfly => home + lift(wander(0.55) * 1.5, 0.75 + 0.35 * (t * 1.7).sin() + 0.12 * (t * 9.0).sin()),
            Kind::Bee => home + lift(wander(1.3) * 0.5, 0.36 + 0.14 * (t * 2.9).sin()),
            Kind::Dragonfly => {
                // Stands in the air, then is somewhere else at once.
                let (stop, part) = ((t * 0.8).floor(), (t * 0.8).fract());
                let spot = |n: f32| ahead(n * 2.4 + c * 9.0) * (0.8 + 1.7 * (n * 1.7 + a).sin().abs());
                let go = ((part - 0.8) / 0.2).clamp(0.0, 1.0);
                home + lift(spot(stop).lerp(spot(stop + 1.0), go), 0.9 + 0.3 * (stop * 1.3).sin() + 0.02 * (t * 14.0).sin())
            }
            _ => home + lift(wander(0.3) * 3.2, 1.0 + 0.6 * (t * 0.5 + c * 5.0).sin()),
        }
    };
    if kind == Kind::Firefly && (t * 1.6 + c * 20.0).sin() < 0.35 {
        return None;
    }
    let at = place(t);
    let way = flat(place(t + 0.05) - at);
    let mut body = Creature::new(kind, at, 0.0, &mut Luck(luck.0));
    body.size = if kind == Kind::Firefly { 1.6 } else { 1.25 };
    body.yaw = if way.length_squared() > 1e-8 { yaw_of(way) } else { c * 6.0 };
    body.ground = None;
    // A butterfly now and then sits on its flower.
    if kind == Kind::Butterfly && (t * 0.21).sin() > 0.75 {
        (body.pose, body.at) = (Pose::Sit, home + lift(ahead(c * 6.0) * 0.32, 0.3));
    }
    Some(body)
}

pub fn draw(places: &Places, air: &Air, eye: &Eye, shapes: &Shapes, out: &mut Batch) -> usize {
    let mut many = 0;
    let here = flat(eye.at);
    for kind in [Kind::Firefly, Kind::Butterfly, Kind::Bee, Kind::Dragonfly] {
        let Some((reach, each)) = about(kind, air) else { continue };
        let homes = match kind {
            Kind::Dragonfly => &places.banks,
            Kind::Firefly => &places.tufts,
            _ => &places.flowers,
        };
        // Fireflies also dance over the wetland's mud, butterflies and bees also in the high grass.
        let more = if kind == Kind::Firefly { &places.banks } else { &places.tufts };
        let all = homes.around(here, reach).chain(more.around(here, reach).filter(|_| kind != Kind::Dragonfly));
        // Where one is takes some twenty sines: most homes are beside or behind the camera.
        for (_, home) in all.filter(|(_, home)| eye.may_see(*home, strays(kind))) {
            let some = luck_of(flat(home), 5 + kind as u64).below(each + 1);
            for number in 0..some {
                if many >= MOST {
                    return many;
                }
                if let Some(body) = fly(kind, home, number, eye.time).filter(|b| eye.sees(b.at, reach).is_some()) {
                    shapes.draw(&body, eye, out);
                    many += 1;
                }
            }
        }
    }
    many
}

/// Where the flowers of a patch stand, how high they are and which of four colours they have.
pub fn flowers(home: Vec3) -> impl Iterator<Item = (Vec3, f32, usize)> {
    let mut luck = luck_of(flat(home), 21);
    let way = ahead(luck.between(0.0, 6.0));
    (0..6).map(move |_| {
        let p = way * luck.between(-0.45, 0.45) + left(way) * luck.between(-0.45, 0.45);
        (home + lift(p, 0.0), luck.between(0.2, 0.34), luck.below(4))
    })
}
