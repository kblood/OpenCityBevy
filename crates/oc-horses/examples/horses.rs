//! Draws the horses and their stable to a PNG on the CPU, in the light of the game's midday, and rides the ways without a window.
//!
//! `cargo run -p oc-horses --example horses -- <picture> <out.png>`, where `<picture>` is `coats`, `gaits`, `places`, `sheet`, which has
//! a little of all three, or `ways`, which draws where horses went by themselves and says how long it took.

use glam::{Vec2, Vec3};
use oc_city::collide::World;
use oc_horses::{
    batch::{Batch, Eye, Looks, Shapes, built, poles},
    breed::{Build, Coat, RESIDENTS},
    course::{FIELD, Race, Stage, grid},
    flat, lift,
    mind::{Guide, Mind, Sees, Task},
    places::*,
    pose::{Head, joints, saddle},
    ride::{Doing, Gait, Horse, News, REARS, Reins, STEP, drive_for},
};
use std::{error::Error, fs::File, io::BufWriter, time::Instant};

const SUN: Vec3 = Vec3::new(0.499, 0.767, 0.403);

struct Picture {
    wide: usize,
    high: usize,
    dots: Vec<Vec3>,
    deep: Vec<f32>,
}

/// A part of the picture with its own camera; `angle` is that of its height.
struct Look {
    corner: (usize, usize),
    size: (usize, usize),
    from: Vec3,
    to: Vec3,
    angle: f32,
}

impl Picture {
    fn new(wide: usize, high: usize) -> Picture {
        Picture { wide, high, dots: vec![Vec3::new(0.60, 0.69, 0.76); wide * high], deep: vec![f32::MAX; wide * high] }
    }

    fn draw(&mut self, b: &Batch, eye: &Look) {
        let ahead = (eye.to - eye.from).normalize();
        let right = ahead.cross(if ahead.y.abs() > 0.99 { Vec3::NEG_Z } else { Vec3::Y }).normalize();
        let up = right.cross(ahead);
        let zoom = 0.5 * eye.size.1 as f32 / (0.5 * eye.angle).tan();
        let middle = Vec2::new(eye.size.0 as f32, eye.size.1 as f32) * 0.5;
        let see = |p: &[f32; 3]| {
            let d = Vec3::from(*p) - eye.from;
            let z = d.dot(ahead);
            Vec3::new(middle.x + d.dot(right) / z * zoom, middle.y - d.dot(up) / z * zoom, z)
        };
        const NEAR: f32 = 0.1;
        let deep = |p: Vec3| (p - eye.from).dot(ahead);
        for face in b.indices.chunks_exact(3) {
            let i = [face[0], face[1], face[2]].map(|i| i as usize);
            let p = i.map(|i| Vec3::from(b.positions[i]));
            // What reaches behind the eye is cut off before it.
            let mut kept: Vec<Vec3> = Vec::new();
            for k in 0..3 {
                let (a, c) = (p[k], p[(k + 1) % 3]);
                let (da, dc) = (deep(a) - NEAR, deep(c) - NEAR);
                if da >= 0.0 {
                    kept.push(a);
                }
                if (da < 0.0) != (dc < 0.0) {
                    kept.push(a.lerp(c, da / (da - dc)));
                }
            }
            for k in 2..kept.len() {
                self.triangle(b, i, [kept[0], kept[k - 1], kept[k]].map(|p| see(&p.to_array())), eye);
            }
        }
    }

    fn triangle(&mut self, b: &Batch, i: [usize; 3], p: [Vec3; 3], eye: &Look) {
        let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[1].y - p[0].y) * (p[2].x - p[0].x);
        if area >= 0.0 || p.iter().any(|p| p.z < 0.01) {
            return;
        }
        let span = |v: [f32; 3], end: usize| {
            let low = v.iter().fold(f32::MAX, |a, b| a.min(*b)).max(0.0) as usize;
            let high = v.iter().fold(f32::MIN, |a, b| a.max(*b)).max(-1.0) + 1.0;
            low..(high as usize).min(end)
        };
        let code = b.colours[i[0]][3];
        for y in span(p.map(|p| p.y), eye.size.1) {
            for x in span(p.map(|p| p.x), eye.size.0) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / area;
                let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])];
                if w.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let near = (0..3).map(|k| w[k] / p[k].z).sum::<f32>();
                let at = (y + eye.corner.1) * self.wide + x + eye.corner.0;
                if 1.0 / near > self.deep[at] {
                    continue;
                }
                let w = [0, 1, 2].map(|k| w[k] / p[k].z / near);
                let of = |f: &dyn Fn(usize) -> Vec3| f(i[0]) * w[0] + f(i[1]) * w[1] + f(i[2]) * w[2];
                if code == 7 {
                    let uv = of(&|k| Vec2::from(b.uvs[k]).extend(0.0));
                    if (Vec2::new(uv.x, uv.y) * 2.0 - 1.0).length() < 0.8 {
                        self.dots[at] *= 0.72;
                    }
                    continue;
                }
                let n = of(&|k| Vec3::from_slice(&[0, 1, 2].map(|a| f32::from(b.normals[k][a]) / 127.0))).normalize_or(Vec3::Y);
                let base = of(&|k| Vec3::from_slice(&[0, 1, 2].map(|a| f32::from(b.colours[k][a]) / 255.0)));
                let light = Vec3::new(0.40, 0.38, 0.38).lerp(Vec3::new(0.54, 0.58, 0.66), n.y * 0.5 + 0.5)
                    + Vec3::new(0.66, 0.60, 0.48) * n.dot(SUN).max(0.0);
                self.dots[at] = (base * light).clamp(Vec3::ZERO, Vec3::ONE);
                self.deep[at] = 1.0 / near;
            }
        }
    }

    fn save(&self, path: &str) -> Result<(), Box<dyn Error>> {
        let mut file = png::Encoder::new(BufWriter::new(File::create(path)?), self.wide as u32, self.high as u32);
        file.set_color(png::ColorType::Rgb);
        file.set_depth(png::BitDepth::Eight);
        // The colours of the game's own picture: 32 steps each.
        let bytes: Vec<u8> = self.dots.iter().flat_map(|p| ((*p * 31.0).round() / 31.0 * 255.0).to_array().map(|v| v as u8)).collect();
        file.write_header()?.write_image_data(&bytes)?;
        Ok(())
    }
}

/// Ground of one colour.
fn floor(out: &mut Batch, at: Vec3, half: f32, colour: u32) {
    let mut b = Brick::on(at.x, at.y - 0.06, at.z, [half * 2.0, 0.04, half * 2.0], colour);
    b.solid = None;
    out.brick(&b);
}

/// Somebody made of sticks, where the figures put a rider.
fn somebody(h: &Horse, head: &Head, looks: Looks, shapes: &mut Shapes, out: &mut Batch) -> [Vec3; 2] {
    let s = saddle(h, &joints(h, head, shapes.model(looks), 0.0));
    let up = s.turn * Vec3::Y;
    let front = s.turn * Vec3::Z;
    let neck = s.hip + (up + front * s.lean).normalize() * 0.55;
    out.stick(s.hip, neck, 0.15, [0x3f6d8a; 3]);
    out.stick(neck + up * 0.08, neck + up * 0.32, 0.1, [0x2a2320, 0xd0a080, 0xd0a080]);
    for i in 0..2 {
        let side = (s.feet[i] - s.hip).dot(s.turn * Vec3::X).signum();
        let knee = s.hip.lerp(s.feet[i], 0.45) + front * 0.24 + s.turn * Vec3::X * side * 0.05;
        out.stick(s.hip + s.turn * Vec3::X * side * 0.1, knee, 0.085, [0x4a4038; 3]);
        out.stick(knee, s.feet[i], 0.065, [0x2a201a; 3]);
        out.stick(neck + s.turn * Vec3::X * side * 0.17, s.hands[i], 0.05, [0x3f6d8a; 3]);
    }
    s.hands
}

fn one(h: &Horse, head: &Head, looks: Looks, rider: bool, shapes: &mut Shapes, eye: &Look) -> Batch {
    let mut b = Batch::default();
    let hands = rider.then(|| somebody(h, head, looks, shapes, &mut b));
    let see = Eye { at: eye.from, forward: (eye.to - eye.from).normalize(), time: 1.0 };
    shapes.draw(h, head, looks, rider, hands, &see, &mut b);
    b
}

/// The horses, the builds beside each other, riders of all three, what a horse does, and the stable.
fn sheet() -> Picture {
    let (w, h) = (320, 220);
    let mut out = Picture::new(w * 4, h * 6 + 360 * 2);
    let mut shapes = Shapes::default();
    let (beside, before) = (Vec3::new(4.6, 1.7, 1.8), Vec3::new(1.4, 1.9, 4.6));
    let tile = |i: usize, from: Vec3, angle: f32| Look {
        corner: (i % 4 * w, i / 4 * h),
        size: (w, h),
        from,
        to: Vec3::new(0.0, 1.15, 0.1),
        angle,
    };
    let mut show = |eye: Look, all: &[(Horse, Head, Looks, bool)]| {
        let mut b = Batch::default();
        floor(&mut b, Vec3::ZERO, 9.0, 0x7f9a55);
        out.draw(&b, &eye);
        for (horse, head, looks, rider) in all {
            out.draw(&one(horse, head, *looks, *rider, &mut shapes, &eye), &eye);
        }
    };
    let still = |build: Build| Horse::new(build, Vec3::ZERO, 0.0);
    let but = |mut h: Horse, change: &dyn Fn(&mut Horse)| {
        change(&mut h);
        h
    };
    let bay = |build: Build| Looks { build, coat: Coat::Bay, cloth: 0x2f5a7a };
    let calm = Head::default();
    // Everybody who lives there, and the three builds at one distance.
    for (i, r) in RESIDENTS.iter().enumerate() {
        let looks = Looks { build: r.build, coat: r.coat, cloth: r.cloth };
        show(tile(i, if i % 4 == 3 { before } else { beside }, 0.62), &[(still(r.build), calm, looks, false)]);
    }
    let row: Vec<_> = Build::ALL
        .into_iter()
        .enumerate()
        .map(|(i, build)| (but(still(build), &|h| h.at.z = (i as f32 - 1.0) * 3.0), calm, bay(build), false))
        .collect();
    show(Look { size: (w * 2, h), ..tile(10, Vec3::new(9.0, 1.9, 0.0), 0.36) }, &row);
    // Riders: the paces, the jump, on two legs, and the other two builds.
    let ride = |build: Build, gait: Gait| after(build, Reins { drive: drive_for(gait), ..Reins::default() }, 11.0);
    let mut all: Vec<_> = [Gait::Walk, Gait::Trot, Gait::Canter, Gait::Gallop]
        .map(|gait| (but(ride(Build::Riding, gait), &|h| h.phase = 0.3), calm, bay(Build::Riding), true))
        .to_vec();
    let mut jump = ride(Build::Riding, Gait::Canter);
    (jump.aloft, jump.up, jump.at.y, jump.pitch) = (true, 2.0, 0.6, 0.2);
    let rears = but(still(Build::Riding), &|h| h.doing = Doing::Rears(REARS * 0.5));
    all.extend([
        (jump, calm, bay(Build::Riding), true),
        (rears, Head { calls: 1.0, ..calm }, bay(Build::Riding), true),
        (ride(Build::Heavy, Gait::Trot), calm, bay(Build::Heavy), true),
        (ride(Build::Pony, Gait::Trot), calm, bay(Build::Pony), true),
        (still(Build::Riding), Head { grazes: 1.0, ..calm }, bay(Build::Riding), false),
        (still(Build::Riding), Head { sleeps: 1.0, ..calm }, bay(Build::Riding), false),
        (but(still(Build::Riding), &|h| (h.doing, h.lies) = (Doing::Down(3.0), 1.0)), calm, bay(Build::Riding), false),
        (ride(Build::Riding, Gait::Walk), calm, bay(Build::Riding), true),
    ]);
    for (i, one) in all.into_iter().enumerate() {
        let mut eye = tile(i + 12, if i == 11 { before } else { Vec3::new(5.2, 1.8, 0.8) }, 0.62);
        if matches!(i, 4 | 5) {
            // Over a fence and on two legs a horse needs more room above.
            (eye.to.y, eye.angle) = (1.5, 0.78);
        }
        show(eye, &[one]);
    }
    let all = grounds();
    for (i, k) in [1, 3, 4, 5].into_iter().enumerate() {
        let (from, to, angle) = VIEWS[k];
        let eye = Look { corner: (i % 2 * w * 2, h * 6 + i / 2 * 360), size: (w * 2, 360), from, to, angle };
        view(&all, &eye, &mut shapes, &mut out);
    }
    out
}

/// Rides for so long on open ground and gives the horse as it is then.
fn after(build: Build, reins: Reins, seconds: f32) -> Horse {
    let (world, mut news) = (World::default(), Vec::new());
    let mut h = Horse::new(build, Vec3::ZERO, 0.0);
    for _ in 0..(seconds / STEP) as usize {
        h.step(&reins, &world, true, &mut news);
    }
    h.at = Vec3::ZERO.with_y(h.at.y);
    h
}

fn coats() -> Picture {
    let (w, h) = (300, 220);
    let mut out = Picture::new(w * 4, h * 4);
    let mut shapes = Shapes::default();
    for (i, r) in RESIDENTS.iter().enumerate().map(|(i, r)| (i, (r.build, r.coat, r.cloth))).chain(
        [(Build::Heavy, Coat::Black, 0x7a2f2f), (Build::Pony, Coat::Palomino, 0x33486a), (Build::Heavy, Coat::Piebald, 0x2f5a7a)]
            .into_iter()
            .enumerate()
            .map(|(i, r)| (i + 10, r)),
    ) {
        let looks = Looks { build: r.0, coat: r.1, cloth: r.2 };
        let horse = Horse::new(r.0, Vec3::ZERO, 0.0);
        let from = if i % 4 == 3 { Vec3::new(1.4, 1.9, 4.6) } else { Vec3::new(4.6, 1.7, 1.8) };
        let eye = Look { corner: (i % 4 * w, i / 4 * h), size: (w, h), from, to: Vec3::new(0.0, 1.05, 0.1), angle: 0.62 };
        let mut b = one(&horse, &Head::default(), looks, i % 2 == 0, &mut shapes, &eye);
        floor(&mut b, Vec3::ZERO, 9.0, 0x7f9a55);
        out.draw(&b, &eye);
    }
    out
}

fn gaits() -> Picture {
    let (w, h) = (300, 220);
    let mut out = Picture::new(w * 4, h * 5);
    let mut shapes = Shapes::default();
    let looks = Looks { build: Build::Riding, coat: Coat::Bay, cloth: 0x2f5a7a };
    let go = |gait: Gait, seconds: f32| after(Build::Riding, Reins { drive: drive_for(gait), ..Reins::default() }, seconds);
    let mut all: Vec<(Horse, Head, bool)> = Vec::new();
    // Four moments of each gait, a quarter of a stride apart.
    for gait in [Gait::Walk, Gait::Trot, Gait::Canter, Gait::Gallop] {
        let mut h = go(gait, 11.0);
        for k in 0..4 {
            h.phase = k as f32 / 4.0 + 0.05;
            all.push((h, Head::default(), true));
        }
    }
    let still = Horse::new(Build::Riding, Vec3::ZERO, 0.0);
    let (mut rears, mut lies) = (still, still);
    rears.doing = Doing::Rears(REARS * 0.5);
    (lies.doing, lies.lies) = (Doing::Down(3.0), 1.0);
    let mut jump = go(Gait::Canter, 6.0);
    (jump.aloft, jump.up, jump.at.y, jump.pitch) = (true, 2.0, 0.6, 0.2);
    all.push((jump, Head::default(), true));
    all.push((rears, Head { calls: 1.0, ..Head::default() }, true));
    all.push((still, Head { grazes: 1.0, ..Head::default() }, false));
    all.push((lies, Head::default(), false));
    for (i, (horse, head, rider)) in all.iter().enumerate() {
        let eye = Look {
            corner: (i % 4 * w, i / 4 * h),
            size: (w, h),
            from: Vec3::new(5.2, 1.7, 0.8),
            to: Vec3::new(0.0, 1.25, 0.1),
            angle: 0.62,
        };
        let mut b = one(horse, head, looks, *rider, &mut shapes, &eye);
        floor(&mut b, Vec3::ZERO, 9.0, 0x7f9a55);
        out.draw(&b, &eye);
    }
    out
}

/// The grounds with everybody at home.
fn grounds() -> Batch {
    let mut b = Batch::default();
    floor(&mut b, Vec3::new(-800.0, -0.08, 740.0), 400.0, 0x9aa06a);
    for (piece, ..) in built() {
        let first = b.positions.len() as u32;
        b.positions.extend(piece.positions);
        b.normals.extend(piece.normals);
        b.uvs.extend(piece.uvs);
        b.colours.extend(piece.colours);
        b.indices.extend(piece.indices.iter().map(|i| i + first));
    }
    (0..FENCES.len()).for_each(|i| poles(i, i != 2, &mut b));
    b
}

const VIEWS: [(Vec3, Vec3, f32); 8] = [
    (Vec3::new(-700.0, 120.0, 900.0), Vec3::new(-850.0, 0.0, 770.0), 1.0),
    (Vec3::new(-690.0, 6.0, 690.0), Vec3::new(-764.0, 2.0, 701.0), 1.0),
    (Vec3::new(-716.0, 3.0, 706.0), Vec3::new(-764.0, 2.0, 700.0), 1.0),
    (Vec3::new(-766.0, 2.4, 700.0), Vec3::new(-790.0, 1.3, 700.0), 1.2),
    (Vec3::new(-705.0, 5.0, 742.0), Vec3::new(-760.0, 0.5, 770.0), 1.0),
    (Vec3::new(-880.0, 3.4, 775.0), Vec3::new(-915.0, 1.5, 781.0), 1.1),
    (Vec3::new(-880.0, 4.0, 700.0), Vec3::new(-930.0, 5.0, 712.0), 1.0),
    (Vec3::new(-958.5, 10.6, 712.0), Vec3::new(-700.0, 6.0, 690.0), 1.1),
];

/// The grounds and all horses where they are by day.
fn view(ground: &Batch, eye: &Look, shapes: &mut Shapes, out: &mut Picture) {
    out.draw(ground, eye);
    for (k, r) in RESIDENTS.iter().enumerate() {
        let (at, yaw) = if r.grazes { pasture(k) } else { stall(k) };
        let looks = Looks { build: r.build, coat: r.coat, cloth: r.cloth };
        let head = Head { grazes: r.grazes as u32 as f32, ..Head::default() };
        out.draw(&one(&Horse::new(r.build, at, yaw), &head, looks, false, shapes, eye), eye);
    }
}

fn places() -> Picture {
    let (w, h) = (640, 360);
    let mut out = Picture::new(w * 2, h * 4);
    let (all, mut shapes) = (grounds(), Shapes::default());
    for (i, (from, to, angle)) in VIEWS.into_iter().enumerate() {
        view(&all, &Look { corner: (i % 2 * w, i / 2 * h), size: (w, h), from, to, angle }, &mut shapes, &mut out);
    }
    out
}

fn ways() -> Picture {
    let mut out = Picture::new(1200, 1000);
    let mut b = grounds();
    let mut world = World::default();
    world.add(solids());
    let mut news = Vec::new();
    let line = |a: Vec3, z: Vec3, colour: u32, b: &mut Batch| {
        if a.distance(z) > 0.01 {
            b.stick(a + Vec3::Y * 14.0, z + Vec3::Y * 14.0, 0.4, [colour; 3]);
        }
    };
    // Every horse out of its box, to the yard and to the paddock, and back.
    for (i, r) in RESIDENTS.iter().enumerate() {
        for yard in [true, false] {
            let (at, yaw) = stall(i);
            let mut h = Horse::new(r.build, at, yaw);
            let mut mind = Mind::new(i as u64, Task::Waits);
            let way = way_out(i, yard);
            let mut back = way.to_vec();
            back.reverse();
            for (leg, (to, home)) in [(way[1..].to_vec(), false), (back, true)].into_iter().enumerate() {
                mind.send(to, if home { yaw } else { 0.0 }, home);
                let (mut t, mut last, mut bumps) = (0.0, h.at, 0);
                while matches!(mind.task, Task::Leads(..)) && t < 90.0 {
                    let reins = mind.think(&h, &world, &Sees { hour: 12.0, me: None, aside: Vec2::ZERO, back: Vec2::ZERO, dt: STEP });
                    h.step(&reins, &world, false, &mut news);
                    bumps += news.drain(..).filter(|n| matches!(n, News::Bumps { .. } | News::Balks(_))).count();
                    t += STEP;
                    if h.at.distance(last) > 1.0 {
                        line(last, h.at, if yard { 0x2040ff } else { 0xff40ff }, &mut b);
                        last = h.at;
                    }
                }
                let end = if home { flat(at) } else { way[3] };
                let off = flat(h.at).distance(end);
                println!("{:14} yard {yard:5} leg {leg}: {t:5.1} s, {off:.2} m off, {bumps} bumps, stuck {:.1}", r.name, mind.stuck);
            }
        }
    }
    // To the rail in the yard.
    for (k, (post, yaw)) in RAIL.into_iter().enumerate() {
        let mut h = Horse::new(Build::Heavy, lift(way_out(0, true)[1], 0.0), 0.0);
        let mut mind = Mind::new(9, Task::Waits);
        let mut way = way_out(0, true)[2..].to_vec();
        way.extend([post + Vec3::Z * 4.5, post].map(flat));
        mind.send(way, yaw, false);
        let mut t = 0.0;
        while matches!(mind.task, Task::Leads(..)) && t < 60.0 {
            let reins = mind.think(&h, &world, &Sees { hour: 12.0, me: None, aside: Vec2::ZERO, back: Vec2::ZERO, dt: STEP });
            h.step(&reins, &world, false, &mut news);
            t += STEP;
        }
        println!(
            "rail {k}: {t:.1} s, {:.2} m off, bumps {}",
            h.at.distance(post),
            news.drain(..).filter(|n| !matches!(n, News::Beat)).count()
        );
    }
    // Once round the trail.
    let (at, yaw, _) = on_trail(0.0);
    let mut h = Horse::new(Build::Riding, lift(at, 0.0), yaw);
    let mut guide = Guide::new(TRAIL.to_vec(), Gait::Trot, true);
    guide.next = 1;
    let (began, mut last, mut t, mut slow, mut worst) = (Instant::now(), h.at, 0.0, 0.0, 0.0f32);
    while guide.next != 0 && t < 600.0 {
        let reins = guide.reins(&h, &world, 12.0, STEP);
        h.step(&reins, &world, true, &mut news);
        t += STEP;
        slow = if h.speed < 0.5 { slow + STEP } else { 0.0 };
        worst = worst.max(slow);
        if h.at.distance(last) > 2.0 {
            line(last, h.at, 0xffff20, &mut b);
            last = h.at;
        }
    }
    let bad = news.drain(..).filter(|n| !matches!(n, News::Beat)).count();
    println!("trail: {t:.0} s of {:.0} m, stood {worst:.1} s, {bad} mishaps, {:?} to reckon", trail_length(), began.elapsed());
    // Up the hill and down again.
    for build in Build::ALL {
        let mut guide = Guide::new(CLIMB.iter().chain(CLIMB.iter().rev().skip(1)).copied().collect(), Gait::Trot, false);
        let mut h = Horse::new(build, lift(TRAIL[CLIMB_AT], 0.0), 0.0);
        let (mut t, mut top) = (0.0, 0.0f32);
        while !guide.done() && t < 200.0 {
            let reins = guide.reins(&h, &world, 12.0, STEP);
            h.step(&reins, &world, true, &mut news);
            t += STEP;
            top = top.max(h.at.y);
        }
        println!(
            "hill {build:?}: {t:.0} s, up to {top:.1} m, ends at {}: {:?}",
            h.at,
            news.drain(..).filter(|n| !matches!(n, News::Beat)).collect::<Vec<_>>()
        );
    }
    // A race that somebody rides along the middle, with all they have.
    let mut race = Race::new();
    let mut field = [0, 1, 2, 3].map(|i| {
        let (p, yaw) = on_track(LAP - 36.0 - 8.0 * i as f32, -3.9 + 2.6 * i as f32);
        Horse::new([Build::Riding, RESIDENTS[7].build, RESIDENTS[8].build, RESIDENTS[9].build][i.min(3)], lift(p, 0.0), yaw)
    });
    let mut told = Vec::new();
    let (mut t, mut mishaps) = (0.0, [0; FIELD]);
    while t < 300.0 && !told.iter().any(|t| matches!(t, oc_horses::course::Told::Raced(..) | oc_horses::course::Told::Stopped(_))) {
        for (i, count) in mishaps.iter_mut().enumerate() {
            let own = field[i];
            let others = field.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, h)| h.at).collect::<Vec<_>>();
            let reins = if i == 0 {
                // Like a player who gallops until the horse is nearly spent.
                let r = race.reins(0, &own, 12.0);
                if own.breath < 0.15 { Reins { drive: 0.75_f32.min(r.drive), ..r } } else { r }
            } else {
                race.reins(i, &own, oc_horses::mind::room(&own, others.into_iter()))
            };
            field[i].step(&reins, &world, true, &mut news);
            *count += news.drain(..).filter(|n| !matches!(n, News::Beat | News::Spent)).count();
        }
        let ready = (1..FIELD).all(|i| flat(field[i].at).distance(grid(i).0) < 0.9 && field[i].speed.abs() < 0.3);
        race.step(field.map(|h| flat(h.at)), ready, STEP, &mut told);
        t += STEP;
        if (t % 0.5) < STEP && matches!(race.stage, Stage::Runs(_)) {
            for (i, h) in field.iter().enumerate() {
                line(h.at, h.at + Vec3::X * 0.8, [0xffffff, 0xff2020, 0x20ff20, 0x20ffff][i], &mut b);
            }
        }
    }
    println!("race: {t:.0} s, mishaps {mishaps:?}, {:?}", race.field);
    for t in &told {
        println!("  {t:?}");
    }
    let middle = (GROUNDS.0 + GROUNDS.1) / 2.0;
    let eye = Look {
        corner: (0, 0),
        size: (out.wide, out.high),
        from: lift(middle, 700.0) + Vec3::Z * 0.1,
        to: lift(middle, 0.0),
        angle: 2.0 * (128.0f32 / 700.0).atan(),
    };
    out.draw(&b, &eye);
    out
}

/// How many points the shapes have, and how far they reach below and above the ground.
fn counts() {
    let mut shapes = Shapes::default();
    for build in Build::ALL {
        let looks = Looks { build, coat: Coat::Bay, cloth: 1 };
        let mut h = Horse::new(build, Vec3::ZERO, 0.0);
        for (doing, speed, lies) in
            [(Doing::Goes, 0.0, 0.0), (Doing::Goes, 12.0, 0.0), (Doing::Rears(REARS / 2.0), 0.0, 0.0), (Doing::Down(3.0), 0.0, 1.0)]
        {
            (h.doing, h.speed, h.lies) = (doing, speed, lies);
            let mut b = Batch::default();
            let eye = Eye { at: Vec3::new(6.0, 2.0, 0.0), forward: Vec3::NEG_X, time: 3.0 };
            shapes.draw(&h, &Head { grazes: 0.7, ..Head::default() }, looks, true, None, &eye, &mut b);
            let ends = b.positions.iter().fold((9.0f32, 0.0f32), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            println!("{build:?} {doing:?}: {} points, y {ends:.2?}", b.positions.len());
        }
    }
    let pieces = built();
    println!("places: {} pieces, {} points", pieces.len(), pieces.iter().map(|p| p.0.positions.len()).sum::<usize>());
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, what, path] = &args[..] else { return Err("which picture, and where to?".into()) };
    let picture = match what.as_str() {
        "coats" => coats(),
        "gaits" => gaits(),
        "places" => places(),
        "sheet" => sheet(),
        "ways" => {
            counts();
            ways()
        }
        _ => return Err("no such picture".into()),
    };
    picture.save(path)
}
