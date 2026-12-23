//! `--unseen`: what stands in the way without being drawn. Every solid box of the running game is held against the city file and the
//! boxes that come and go; those that nothing covers are told, by the place where they stand. Then it ends.

use crate::{draw::Picture, lively::Lively};
use bevy::prelude::*;
use oc_contract::{Clock, Teleport, Town};
use opencity_bevy::game::Game;
use std::collections::HashMap;

/// So far from a drawn box still counts as covered.
const SLACK: f32 = 0.3;
const CELL: f32 = 8.0;

type Box3 = [Vec3; 2];

fn cells(b: &Box3) -> impl Iterator<Item = IVec2> + use<> {
    let of = |v: f32| (v / CELL).floor() as i32;
    let (x, z) = (of(b[0].x)..=of(b[1].x), of(b[0].z)..=of(b[1].z));
    x.flat_map(move |x| z.clone().map(move |z| IVec2::new(x, z)))
}

pub fn tell(clock: Res<Clock>, town: Option<Res<Town>>, picture: Res<Picture>, lively: Res<Lively>, mut exit: MessageWriter<AppExit>) {
    let Some(town) = town.filter(|_| clock.seconds > 3.0) else { return };
    let metres = |v: i32| v as f32 / 65536.0;
    let mut drawn: HashMap<IVec2, Vec<Box3>> = HashMap::new();
    let mut put = |low: Vec3, high: Vec3| {
        let b = [low - SLACK, high + SLACK];
        cells(&b).for_each(|c| drawn.entry(c).or_default().push(b));
    };
    for s in &picture.city.solids {
        put([s.x0, s.y0, s.z0].map(metres).into(), [s.x1, s.y1, s.z1].map(metres).into());
    }
    for (middle, half) in lively.all() {
        put(middle - half, middle + half);
    }
    let covered = |p: Vec3| {
        let at = (Vec2::new(p.x, p.z) / CELL).floor().as_ivec2();
        drawn.get(&at).is_some_and(|l| l.iter().any(|b| p.cmpge(b[0]).all() && p.cmple(b[1]).all()))
    };
    let steps = [-0.8f32, 0.0, 0.8];
    let points: [Vec3; 27] = std::array::from_fn(|i| Vec3::new(steps[i / 9], steps[i / 3 % 3], steps[i % 3]));
    let mut bare: HashMap<IVec2, Vec<(Vec3, Vec3, f32)>> = HashMap::new();
    let (mut all, mut open) = (0, 0);
    town.solids.solids_between(Vec2::splat(-1e5), Vec2::splat(1e5), -50.0, 500.0, |b| {
        // One steps over it, or walks below.
        let floor = town.solids.ground(Vec2::new(b.centre.x, b.centre.z), 0.0, 0.0).min(b.bottom());
        if b.top() - floor < 0.35 || b.half.y < 0.12 {
            return;
        }
        all += 1;
        let turn = b.axes;
        let seen = points.iter().filter(|p| covered(b.centre + turn * (**p * b.half))).count();
        if seen < 9 {
            open += 1;
            let at = (Vec2::new(b.centre.x, b.centre.z) / 32.0).floor().as_ivec2();
            bare.entry(at).or_default().push((b.centre, b.half * 2.0, b.axes.z_axis.x.atan2(b.axes.z_axis.z)));
        }
    });
    println!("unseen: {open} of {all} boxes that stand in the way");
    let mut bare: Vec<_> = bare.into_iter().collect();
    bare.sort_by_key(|(c, l)| (std::cmp::Reverse(l.len()), c.x, c.y));
    for (c, list) in bare {
        println!("unseen {} {}: {}", c.x * 32 + 16, c.y * 32 + 16, list.len());
        for (at, size, yaw) in list {
            println!("  {:.1} {:.1} {:.1}  {:.2} x {:.2} x {:.2}  {yaw:.2}", at.x, at.y, at.z, size.x, size.y, size.z);
        }
    }
    exit.write(AppExit::Success);
}

/// `--from 88,30,88,44:5,10`: where the player stands, where he looks, and if wanted the day (Saturday is 5) and the hour at which
/// it begins, to see what is there only at times.
#[derive(Resource)]
pub struct From(pub Vec<f32>);

pub fn from(
    mut from: ResMut<From>,
    mut clock: ResMut<Clock>,
    (game, town): (Option<Res<Game>>, Option<Res<Town>>),
    mut teleport: MessageWriter<Teleport>,
) {
    let (Some(game), Some(town), &[x, z, to_x, to_z, ref when @ ..]) = (game, town, &from.0[..]) else { return };
    if clock.seconds < 0.5 {
        return;
    }
    if let &[day, hour] = when {
        (clock.day, clock.hour) = (day as u32, hour);
    }
    let at = Vec3::new(x, town.solids.ground(Vec2::new(x, z), 3.0, 0.2), z);
    teleport.write(Teleport { who: game.me, at, yaw: (to_x - x).atan2(to_z - z) });
    from.0.clear();
}
