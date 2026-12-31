//! Moves every person and car of a frame at once: the city's solids, each other, and who hit whom. No Bevy systems here, so it can
//! be tested and timed by itself; `core.rs` fills it from the entities and writes the result back.

use crate::{
    car::{self, Car, Model, Pedals},
    collide::World,
    join::water::Land,
    player::{HEIGHT, RADIUS, STEP_UP, Walker},
    ride,
};
use bevy::{
    math::{Vec2, Vec3},
    prelude::{Component, Entity},
};
use oc_bodywork::roof::Profile;
use oc_contract::Motion;
use oc_vehicles::bike::Bike;

/// A guided car hit harder than this (metres a second) loses its guide.
const SHOVE: f32 = 2.2;
/// Softer touches are not worth a message.
const TOUCH: f32 = 1.5;
/// A car touching a person faster than this knocks the person over; slower, it only pushes.
const STRIKE: f32 = 1.6;
/// Everything moves in ticks of this length, however many frames are drawn, so a run gives the same result at 30 and at 120 frames
/// a second. What is left of a frame is only added to the picture ([`Sim::ahead`]).
pub const TICK: f32 = 2.0 * car::STEP;
/// Nobody drives and nobody is near: such cars wait until the player comes closer.
const ASLEEP: f32 = 150.0;

/// A person's state that only core needs. `down` counts only while the body has come to rest.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Knocked {
    /// Seconds still to lie, or to stand still while `limp` is false.
    pub down: f32,
    pub limp: bool,
    /// Seconds in all since it began; nobody lies longer than a few.
    pub since: f32,
    /// No second knock from a car within this time.
    pub safe: f32,
    /// Ignores this car until clear of it: the one just left.
    pub leaving: Option<Entity>,
    /// Core set [`oc_contract::Act::Limp`] for this knock, and takes it back.
    pub shown: bool,
    /// Time not yet walked, for people far away.
    pub owed: f32,
    /// A jump asked for in a frame that had no tick.
    pub hop: bool,
    /// Stands on top of a car.
    pub on_car: bool,
}

pub struct Auto {
    pub entity: Entity,
    pub model: usize,
    pub car: Car,
    /// With two wheels this is what drives; `car` only shows it to the others.
    pub bike: Option<Bike>,
    pub pedals: Pedals,
    pub motion: Motion,
    /// Somebody has the wheel. Such a car never falls asleep and rolls when the pedals are free.
    pub driven: bool,
    /// Rolls on without anybody at the wheel; otherwise an empty car stands on its handbrake.
    pub coasting: bool,
    pub moved: bool,
}

impl Auto {
    fn resting(&self) -> bool {
        self.car.resting() && self.bike.as_ref().is_none_or(Bike::still)
    }
}

pub struct Foot {
    pub entity: Entity,
    pub walker: Walker,
    pub knocked: Knocked,
    /// Wanted world velocity.
    pub want: Vec2,
    pub face: Option<f32>,
    pub jump: bool,
    pub motion: Motion,
    /// The player's own steps are finer and never put off.
    pub player: bool,
    pub dead: bool,
    pub moved: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub car: Entity,
    pub other: Option<Entity>,
    pub speed: f32,
    pub at: Vec3,
    /// The same point on each mesh, before the next driving step can carry either car past it.
    pub local: [Vec3; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub who: Entity,
    pub car: Entity,
    pub speed: f32,
    pub at: Vec3,
}

/// Points sorted by square cell, for finding neighbours.
#[derive(Default)]
pub struct Grid {
    size: f32,
    cells: Vec<(u32, u32)>,
}

impl Grid {
    fn column(&self, v: f32) -> u32 {
        ((v / self.size).floor() + 32768.0).clamp(0.0, 65535.0) as u32
    }

    pub fn fill(&mut self, size: f32, points: impl Iterator<Item = Vec2>) {
        self.size = size;
        self.cells.clear();
        for (i, p) in points.enumerate() {
            let key = self.column(p.y) << 16 | self.column(p.x);
            self.cells.push((key, i as u32));
        }
        self.cells.sort_unstable();
    }

    /// Visits everything in the cells within `reach`; the caller measures the true distance.
    pub fn around(&self, p: Vec2, reach: f32, mut visit: impl FnMut(usize)) {
        let (x0, x1) = (self.column(p.x - reach), self.column(p.x + reach));
        for z in self.column(p.y - reach)..=self.column(p.y + reach) {
            let first = self.cells.partition_point(|c| c.0 < (z << 16 | x0));
            for &(_, i) in self.cells[first..].iter().take_while(|c| c.0 <= (z << 16 | x1)) {
                visit(i as usize);
            }
        }
    }
}

#[derive(Default)]
pub struct Sim {
    /// Where the other players are, when friends play together: what drives near one of them is awake too. Alone none.
    pub(crate) friends: Vec<Vec2>,
    pub autos: Vec<Auto>,
    pub feet: Vec<Foot>,
    pub hits: Vec<Hit>,
    pub strikes: Vec<Strike>,
    /// Falls that hurt: who, and the speed.
    pub falls: Vec<(Entity, f32)>,
    /// Who was thrown off the top of a car, and how fast that was.
    pub thrown: Vec<(Entity, f32)>,
    /// Time of past frames that did not fill a tick.
    owed: f32,
    tick: u32,
    car_grid: Grid,
    foot_grid: Grid,
    active: Vec<usize>,
    pairs: Vec<(usize, usize)>,
    /// The cars somebody could stand on now.
    pub tops: Vec<Top>,
}

/// The upper side of a car near the player, for the feet.
#[derive(Clone, Copy, Debug)]
pub struct Top {
    centre: Vec2,
    side: Vec2,
    forward: Vec2,
    half: Vec2,
    y: f32,
    roof: Profile,
}
impl Top {
    /// The height of the car at this point, when it has one that is not above `reach`.
    pub fn ground(&self, p: Vec2, reach: f32) -> Option<f32> {
        let d = p - self.centre;
        let local = Vec2::new(d.dot(self.side), d.dot(self.forward));
        let y = self.y + self.roof.at(local.y);
        (local.abs().cmple(self.half).all() && y <= reach).then_some(y)
    }
}
/// Cars whose tops are looked at, and how far from the player.
const TOPS: usize = 6;
const TOPS_NEAR: f32 = 7.0;
/// Whoever stands on a car that is faster than this falls off, m/s.
const HOLDS_ON: f32 = 7.0;

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

fn two<T>(all: &mut [T], i: usize, j: usize) -> (&mut T, &mut T) {
    let (head, tail) = all.split_at_mut(i.max(j));
    if i < j { (&mut head[i], &mut tail[0]) } else { (&mut tail[0], &mut head[j]) }
}

impl Sim {
    /// Short-range contacts with car parts. The grid belongs to the last driving tick.
    pub(crate) fn cars_near(&self, at: Vec2, reach: f32, mut visit: impl FnMut(&Auto)) {
        if self.car_grid.cells.is_empty() {
            return;
        }
        self.car_grid.around(at, reach, |i| {
            if let Some(car) = self.autos.get(i)
                && flat(car.car.position).distance_squared(at) <= reach * reach
            {
                visit(car);
            }
        });
    }

    pub fn clear(&mut self) {
        self.autos.clear();
        self.feet.clear();
        self.hits.clear();
        self.strikes.clear();
        self.falls.clear();
        self.thrown.clear();
    }

    /// Seconds between the last tick and this frame, for drawing moving things where they are by now.
    pub fn ahead(&self) -> f32 {
        self.owed.max(0.0)
    }

    /// One frame for everybody, in whole ticks. `focus` is where the player is; far bodies get coarser steps.
    pub fn step<'a>(&mut self, models: &[Model], land: impl Into<Land<'a>>, focus: Vec2, dt: f32) {
        let land = land.into();
        for a in &mut self.autos {
            a.car.impact = 0.0;
        }
        self.owed += dt;
        let ticks = (self.owed / TICK + 1e-3).floor().clamp(0.0, 12.0);
        self.owed = (self.owed - ticks * TICK).min(TICK);
        for _ in 0..ticks as usize {
            self.tick = self.tick.wrapping_add(1);
            self.car_grid.fill(12.0, self.autos.iter().map(|a| flat(a.car.position)));
            self.drive(models, land.solids, focus);
            self.guided(models);
            let mut tops = std::mem::take(&mut self.tops);
            tops.clear();
            self.car_grid.around(focus, TOPS_NEAR, |j| {
                let a = &self.autos[j];
                let model = &models[a.model];
                let near = flat(a.car.position).distance_squared(focus) < TOPS_NEAR * TOPS_NEAR;
                if near && tops.len() < TOPS && model.bike.is_none() && !a.car.tip.on() {
                    let (centre, side, forward, half) = a.car.plan(model);
                    tops.push(Top { centre, side, forward, half, y: a.car.position.y - a.car.worn.drop, roof: model.roof });
                }
            });
            self.walk(models, land.with(&tops), focus);
            self.tops = tops;
            for a in &mut self.autos {
                if a.motion == Motion::Free && !a.driven && a.pedals.drive == 0.0 && a.resting() {
                    a.coasting = false;
                    a.motion = Motion::Still;
                }
            }
        }
        for f in &mut self.feet {
            f.knocked.hop = f.jump;
        }
    }

    fn note(hits: &mut Vec<Hit>, a: &Auto, b: Option<&Auto>, speed: f32, at: Vec3) {
        if speed < TOUCH {
            return;
        }
        let (car, other) = (a.entity, b.map(|b| b.entity));
        let local = |auto: &Auto| {
            let c = &auto.car;
            // Car.position is the mesh origin, whereas Body.at is the centre of its footprint.
            let d = at - c.position;
            let (s, cos) = c.yaw.sin_cos();
            Vec3::new(cos * d.x - s * d.z, d.y + c.worn.drop, s * d.x + cos * d.z)
        };
        let points = || [local(a), b.map_or(Vec3::ZERO, local)];
        let same = |h: &&mut Hit| h.car == car && h.other == other || Some(h.car) == other && h.other == Some(car);
        match hits.iter_mut().find(same) {
            Some(hit) if hit.speed < speed => {
                (hit.speed, hit.at, hit.local) = (speed, at, points());
                if hit.car != car {
                    hit.local.swap(0, 1);
                }
            }
            Some(_) => {}
            None => hits.push(Hit { car, other, speed, at, local: points() }),
        }
    }

    fn drive(&mut self, models: &[Model], solids: &World, focus: Vec2) {
        self.active.clear();
        self.pairs.clear();
        for (i, a) in self.autos.iter_mut().enumerate() {
            let pushed = a.pedals.drive != 0.0;
            if a.motion == Motion::Still && (pushed || !a.resting()) {
                a.motion = Motion::Free;
            }
            let at = flat(a.car.position);
            let far = [focus].iter().chain(&self.friends).all(|p| at.distance_squared(*p) > ASLEEP * ASLEEP);
            if a.motion == Motion::Free && (pushed || !(far || a.resting())) {
                self.active.push(i);
            }
        }
        for &i in &self.active {
            let reach = 12.0;
            let p = flat(self.autos[i].car.position);
            self.car_grid.around(p, reach, |j| {
                let taken = i == j || j < i && self.active.binary_search(&j).is_ok();
                if !taken && flat(self.autos[j].car.position).distance_squared(p) < reach * reach {
                    self.pairs.push((i, j));
                }
            });
        }
        for k in 0..2 {
            for &i in &self.active {
                let a = &mut self.autos[i];
                // Far away one step a tick is enough.
                let far = flat(a.car.position).distance_squared(focus) > 90.0 * 90.0;
                let h = match (far, k) {
                    (false, _) => car::STEP,
                    (true, 0) => TICK,
                    _ => continue,
                };
                let model = &models[a.model];
                a.moved = true;
                if let (Some(bike), Some(parts)) = (&mut a.bike, &model.bike) {
                    let lost = ride::step(&mut a.car, bike, parts.spec, a.pedals, a.driven, a.coasting, solids, h);
                    if lost > 0.0 {
                        let at = Vec3::new(a.car.touched.x, a.car.position.y + 0.6, a.car.touched.y);
                        Sim::note(&mut self.hits, a, None, lost, at);
                    }
                    a.car.impact = a.car.impact.max(lost);
                    continue;
                }
                let empty = a.pedals.drive == 0.0 && a.pedals.steer == 0.0 && !a.pedals.handbrake;
                let hold = empty && !a.driven && !a.coasting;
                a.car.drive(model, Pedals { handbrake: a.pedals.handbrake || hold, ..a.pedals }, h);
                let before = std::mem::take(&mut a.car.impact);
                a.car.collide(model, solids);
                if a.car.impact > 0.0 {
                    let at = Vec3::new(a.car.touched.x, a.car.position.y + 0.6, a.car.touched.y);
                    Sim::note(&mut self.hits, a, None, a.car.impact, at);
                }
                a.car.impact = a.car.impact.max(before);
                a.car.settle(model, solids, h);
            }
            let mut shoved = vec![];
            for n in 0..self.pairs.len() {
                let (i, j) = self.pairs[n];
                let (a, b) = two(&mut self.autos, i, j);
                let (ma, mb) = (&models[a.model], &models[b.model]);
                let guided = b.motion == Motion::Guided;
                let gentle = guided && a.car.closing(ma, &b.car, mb).is_none_or(|c| c.0 < SHOVE);
                let met = if gentle { a.car.stop_at(ma, &b.car, mb) } else { Car::collide_cars((&mut a.car, ma), (&mut b.car, mb)) };
                let Some((speed, place)) = met else { continue };
                (a.moved, b.moved) = (true, b.moved || !gentle);
                shoved.push(i);
                if !gentle {
                    shoved.push(j);
                }
                let at = Vec3::new(place.x, a.car.position.y + 0.6, place.y);
                Sim::note(&mut self.hits, a, Some(b), speed, at);
                if !gentle && b.motion != Motion::Free {
                    b.motion = Motion::Free;
                    if !self.active.contains(&j) {
                        self.active.push(j);
                    }
                }
            }
            // Nobody is pushed into a wall, not even until the next step: the pushed car may be asleep by then.
            for i in shoved {
                let a = &mut self.autos[i];
                if a.bike.is_none() {
                    let before = a.car.impact;
                    a.car.collide(&models[a.model], solids);
                    a.car.impact = a.car.impact.max(before);
                }
            }
        }
    }

    /// Guided cars do not see each other's metal, so a real crash between two of them, or into a standing car, is found here.
    fn guided(&mut self, models: &[Model]) {
        for i in 0..self.autos.len() {
            let a = &self.autos[i];
            if a.motion != Motion::Guided || a.car.velocity.length_squared() < 1.0 {
                continue;
            }
            let p = flat(a.car.position);
            self.pairs.clear();
            self.car_grid.around(p, 12.0, |j| {
                let b = &self.autos[j];
                let twice = b.motion == Motion::Guided && b.car.velocity.length_squared() >= 1.0 && j < i;
                if i != j && !twice && b.motion != Motion::Free && flat(b.car.position).distance_squared(p) < 100.0 {
                    self.pairs.push((i, j));
                }
            });
            for n in 0..self.pairs.len() {
                let (i, j) = self.pairs[n];
                let (a, b) = two(&mut self.autos, i, j);
                let Some((speed, place)) = a.car.closing(&models[a.model], &b.car, &models[b.model]) else { continue };
                if speed > SHOVE {
                    let at = Vec3::new(place.x, a.car.position.y + 0.6, place.y);
                    Sim::note(&mut self.hits, a, Some(b), speed, at);
                    // Both roll on from here as real cars; the push follows in the next frame.
                    (a.motion, b.motion) = (Motion::Free, Motion::Free);
                }
            }
        }
    }

    fn walk(&mut self, models: &[Model], land: Land, focus: Vec2) {
        for (i, f) in self.feet.iter_mut().enumerate() {
            let far = flat(f.walker.position).distance_squared(focus);
            let turns = if f.player || far < 60.0 * 60.0 {
                1
            } else if far < 120.0 * 120.0 {
                2
            } else {
                4
            };
            f.knocked.owed += TICK;
            if !self.tick.wrapping_add(i as u32).is_multiple_of(turns) {
                continue;
            }
            let time = std::mem::take(&mut f.knocked.owed).min(0.25);
            let k = &mut f.knocked;
            k.safe = (k.safe - time).max(0.0);
            if f.motion == Motion::Guided {
                continue;
            }
            let lying = k.limp || f.dead;
            let jump = std::mem::take(&mut f.jump);
            if !lying && !jump && f.want == Vec2::ZERO && f.face.is_none() && f.walker.idle() && !k.on_car {
                k.down = (k.down - time).max(0.0);
                continue;
            }
            let most = if f.player { car::STEP } else { 1.0 / 28.0 };
            let steps = (time / most - 1e-3).ceil().max(1.0) as usize;
            let h = time / steps as f32;
            let want = f.want * land.pace(f.walker.position);
            for step in 0..steps {
                if lying {
                    f.walker.slump(land, h);
                } else if k.down > 0.0 {
                    f.walker.go(Vec2::ZERO, None, false, land, h);
                } else {
                    f.walker.go(want, f.face, jump && step == 0, land, h);
                }
            }
            if k.down > 0.0 || k.limp {
                k.since += time;
                if !k.limp || f.walker.grounded && f.walker.velocity.length_squared() < 0.3 || k.since > 6.0 {
                    k.down -= time;
                }
                if k.down <= 0.0 {
                    (k.down, k.limp, k.since) = (0.0, false, 0.0);
                }
            }
            let landed = std::mem::take(&mut f.walker.landed);
            if landed > 8.5 {
                self.falls.push((f.entity, landed));
            }
            f.moved = true;
        }
        self.crowd(land.solids);
        for i in 0..self.feet.len() {
            if !self.feet[i].dead {
                self.off_cars(i, models, land.solids);
            }
        }
    }

    /// People do not walk through each other.
    fn crowd(&mut self, solids: &World) {
        self.foot_grid.fill(4.0, self.feet.iter().map(|f| flat(f.walker.position)));
        const APART: f32 = RADIUS * 2.0 * 0.92;
        let stands = |f: &Foot| !f.dead && !f.knocked.limp;
        for i in 0..self.feet.len() {
            if !stands(&self.feet[i]) {
                continue;
            }
            let p = self.feet[i].walker.position;
            self.pairs.clear();
            self.foot_grid.around(flat(p), APART + 0.3, |j| {
                let q = self.feet[j].walker.position;
                if j > i && (p.y - q.y).abs() < 1.4 && flat(p).distance_squared(flat(q)) < APART * APART {
                    self.pairs.push((i, j));
                }
            });
            for n in 0..self.pairs.len() {
                let (i, j) = self.pairs[n];
                let (a, b) = two(&mut self.feet, i, j);
                if !stands(b) {
                    continue;
                }
                let d = flat(b.walker.position) - flat(a.walker.position);
                let gap = d.length();
                if gap >= APART {
                    continue;
                }
                let way = if gap > 1e-3 { d / gap } else { Vec2::from_angle(i as f32 * 2.4) };
                // The player shoulders through; a guided person stays where its guide wants it.
                let give = |f: &Foot| {
                    if f.motion == Motion::Guided {
                        0.0
                    } else if f.player {
                        0.35
                    } else {
                        1.0
                    }
                };
                let (ga, gb) = (give(a), give(b));
                if ga + gb == 0.0 {
                    continue;
                }
                for (f, part) in [(a, -ga / (ga + gb)), (b, gb / (ga + gb))] {
                    if part == 0.0 {
                        continue;
                    }
                    let to = flat(f.walker.position) + way * (APART - gap) * part;
                    f.place(to, solids);
                    let into = way * part.signum();
                    f.walker.velocity -= into * f.walker.velocity.dot(into).min(0.0);
                }
            }
        }
    }

    /// Keeps one person outside every car, and finds out when a car ran into them.
    fn off_cars(&mut self, i: usize, models: &[Model], solids: &World) {
        let f = &mut self.feet[i];
        let p = flat(f.walker.position);
        let mut still_leaving = false;
        f.knocked.on_car = false;
        // Nothing here may outlive the visit, so the few cars near are remembered by number.
        let mut near = [usize::MAX; 8];
        let mut count = 0;
        self.car_grid.around(p, 8.0, |j| {
            if count < near.len() && flat(self.autos[j].car.position).distance_squared(p) < 49.0 {
                near[count] = j;
                count += 1;
            }
        });
        for &j in &near[..count] {
            let a = &mut self.autos[j];
            let model = &models[a.model];
            let feet = f.walker.position.y;
            let climbed = model.bike.is_none() && !a.car.tip.on();
            let above = feet - a.car.position.y;
            if !climbed && above > model.size[1] * 0.9 || above < -1.5 {
                continue;
            }
            let (centre, side, forward, half) = a.car.plan(model);
            let d = flat(f.walker.position) - centre;
            let local = Vec2::new(d.dot(side), d.dot(forward));
            let gap = local - local.clamp(-half, half);
            let distance = gap.length();
            if distance >= RADIUS {
                continue;
            }
            if climbed {
                let top = model.roof.at(local.y);
                if above > top - STEP_UP {
                    if distance == 0.0 && above < top + 0.1 && f.walker.grounded && f.motion != Motion::Guided {
                        let speed = a.car.velocity_at(p).length();
                        if f.rides_on(&a.car, solids) {
                            self.thrown.push((f.entity, speed));
                        }
                    }
                    continue;
                }
                if distance == 0.0
                    && let Some(z) = model.roof.back(above, local.y)
                {
                    // The cabin is a wall for whoever stands on the bonnet.
                    let into = f.walker.velocity.dot(forward) * (local.y - z).signum();
                    f.walker.velocity -= forward * (local.y - z).signum() * into.max(0.0);
                    f.place(p + forward * (z - local.y), solids);
                    continue;
                }
            }
            if f.knocked.leaving == Some(a.entity) {
                still_leaving = true;
                continue;
            }
            let push = if distance > 1e-4 {
                gap * ((RADIUS - distance) / distance)
            } else if half.x - local.x.abs() < half.y - local.y.abs() {
                Vec2::new((half.x + RADIUS - local.x.abs()) * local.x.signum(), 0.0)
            } else {
                Vec2::new(0.0, (half.y + RADIUS - local.y.abs()) * local.y.signum())
            };
            let world = side * push.x + forward * push.y;
            let out = world.normalize_or_zero();
            let metal = a.car.velocity_at(flat(f.walker.position));
            let closing = (metal - f.walker.velocity).dot(out);
            // The car must be the one that moves: running into a parked car is no accident.
            if closing > STRIKE && metal.dot(out) > 1.0 && f.knocked.safe == 0.0 {
                let speed = metal.length();
                let at = f.walker.position + Vec3::Y * 0.8;
                self.strikes.push(Strike { who: f.entity, car: a.entity, speed, at });
                f.walker.throw(metal * 0.85 + out * closing * 0.3, (0.8 + speed * 0.2).min(4.5));
                let limp = speed > 3.5;
                f.knocked = Knocked { down: if limp { 0.8 + (speed * 0.08).min(1.6) } else { 0.35 }, limp, safe: 0.8, ..f.knocked };
                f.knocked.since = 0.0;
                f.motion = Motion::Free;
                if a.motion == Motion::Free {
                    a.car.velocity *= 0.96;
                    a.moved = true;
                }
            }
            if f.motion == Motion::Guided {
                continue;
            }
            let to = flat(f.walker.position) + world;
            f.place(to, solids);
            let along = f.walker.velocity.dot(out);
            f.walker.blocked |= along < -0.1 && along < -0.8 * f.walker.velocity.length();
            let relative = (f.walker.velocity - metal).dot(out).min(0.0);
            if f.knocked.safe == 0.0 {
                f.walker.velocity -= out * relative;
            }
        }
        if !still_leaving {
            f.knocked.leaving = None;
        }
    }
}

impl Foot {
    /// On top of a car: it takes the person along, until it is too fast. True when it threw them off.
    fn rides_on(&mut self, car: &Car, solids: &World) -> bool {
        self.knocked.on_car = true;
        let metal = car.velocity_at(flat(self.walker.position));
        if metal.length_squared() > HOLDS_ON * HOLDS_ON {
            self.walker.throw(metal * 0.5, 2.0);
            self.knocked = Knocked { down: self.knocked.down.max(1.2), limp: true, safe: 0.8, since: 0.0, on_car: false, ..self.knocked };
            self.moved = true;
            return true;
        }
        if metal != Vec2::ZERO {
            self.place(flat(self.walker.position) + metal * TICK, solids);
        }
        false
    }

    /// Moves the body sideways, but never into the city.
    fn place(&mut self, to: Vec2, solids: &World) {
        let y = self.walker.position.y;
        let (p, _) = solids.slide(to, RADIUS, y + STEP_UP, y + HEIGHT);
        (self.walker.position.x, self.walker.position.z) = (p.x, p.y);
        self.moved = true;
    }
}

/// How far a point in the ground plane is outside a car, 0 inside.
pub fn gap(car: &Car, model: &Model, p: Vec2) -> f32 {
    let (centre, side, forward, half) = car.plan(model);
    let d = p - centre;
    (Vec2::new(d.dot(side), d.dot(forward)).abs() - half).max(Vec2::ZERO).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb};
    use std::path::Path;

    fn models() -> Vec<Model> {
        let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
        vec![read("mote_hatch"), read("halden_suv")]
    }
    fn id(n: u32) -> Entity {
        Entity::from_raw_u32(n).unwrap()
    }
    fn auto(n: u32, x: f32, z: f32, speed: f32, motion: Motion) -> Auto {
        let mut car = Car::new(Vec3::new(x, 0.0, z), 0.0);
        car.velocity = Vec2::new(0.0, speed);
        Auto { entity: id(n), model: 0, car, bike: None, pedals: Pedals::default(), motion, driven: false, coasting: false, moved: false }
    }
    fn foot(n: u32, x: f32, z: f32, want: Vec2) -> Foot {
        Foot {
            entity: id(n),
            walker: Walker::new(Vec3::new(x, 0.0, z), 0.0),
            knocked: Knocked::default(),
            want,
            face: None,
            jump: false,
            motion: Motion::Free,
            player: false,
            dead: false,
            moved: false,
        }
    }
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_car_that_rolls_far_from_this_player_goes_on_only_near_a_friend() {
        let (m, world) = (models(), World::default());
        let went = |friends: Vec<Vec2>| {
            let mut sim = Sim { friends, ..Sim::default() };
            let mut car = auto(1, 400.0, 0.0, 10.0, Motion::Free);
            car.coasting = true;
            sim.autos.push(car);
            (0..60).for_each(|_| sim.step(&m, &world, Vec2::ZERO, DT));
            flat(sim.autos[0].car.position).distance(Vec2::new(400.0, 0.0))
        };
        assert!(went(Vec::new()) < 0.01, "it rolled with nobody near");
        assert!(went(vec![Vec2::new(420.0, 30.0)]) > 1.0, "it stopped dead beside the friend");
    }

    #[test]
    fn a_stronger_hit_in_the_opposite_order_keeps_each_cars_point() {
        let a = auto(1, 0.0, 0.0, 10.0, Motion::Free);
        let b = auto(2, 0.0, 4.0, 0.0, Motion::Still);
        let mut hits = vec![];
        Sim::note(&mut hits, &a, Some(&b), 3.0, Vec3::Z * 1.9);
        Sim::note(&mut hits, &b, Some(&a), 9.0, Vec3::Z * 2.0);
        Sim::note(&mut hits, &a, Some(&b), 4.0, Vec3::Z * 2.1);
        assert_eq!(hits.len(), 1);
        let h = hits[0];
        assert_eq!((h.car, h.other, h.speed), (a.entity, Some(b.entity), 9.0));
        assert_eq!(h.local, [Vec3::Z * 2.0, Vec3::NEG_Z * 2.0]);
    }

    #[test]
    fn walkers_go_round_each_other_and_far_ones_keep_the_same_pace() {
        let (m, world) = (models(), World::default());
        let mut sim = Sim::default();
        sim.feet.push(foot(1, 0.0, 0.0, Vec2::Y * 1.4));
        sim.feet.push(foot(2, 0.05, 4.0, Vec2::NEG_Y * 1.4));
        sim.feet.push(foot(3, 300.0, 0.0, Vec2::Y * 1.4));
        for _ in 0..300 {
            sim.step(&m, &world, Vec2::ZERO, DT);
            let gap = sim.feet[0].walker.position.distance(sim.feet[1].walker.position);
            assert!(gap > RADIUS * 1.5, "{gap}");
        }
        let z: Vec<f32> = sim.feet.iter().map(|f| f.walker.position.z).collect();
        assert!(z[0] > 5.0 && z[1] < -1.0, "{z:?}");
        assert!((z[2] - 7.0).abs() < 0.2, "{z:?}");
    }

    #[test]
    fn a_fast_car_strikes_a_person_once_and_a_parked_one_only_blocks() {
        let (m, world) = (models(), World::default());
        let mut sim = Sim::default();
        sim.autos.push(auto(1, 0.0, -10.0, 12.0, Motion::Free));
        sim.autos.push(auto(2, 20.0, 0.0, 0.0, Motion::Still));
        sim.feet.push(foot(3, 0.0, 0.0, Vec2::ZERO));
        sim.feet.push(foot(4, 20.0, -6.0, Vec2::Y * 4.5));
        for _ in 0..90 {
            sim.autos[0].pedals.drive = 0.3;
            sim.step(&m, &world, Vec2::ZERO, DT);
        }
        assert_eq!(sim.strikes.len(), 1, "{:?}", sim.strikes);
        assert_eq!((sim.strikes[0].who, sim.strikes[0].car), (id(3), id(1)));
        assert!(sim.strikes[0].speed > 8.0);
        assert!(sim.feet[0].walker.position.z > 2.0);
        assert!(gap(&sim.autos[1].car, &m[0], flat(sim.feet[1].walker.position)) > RADIUS - 0.05);
        assert_eq!(sim.autos[1].motion, Motion::Still);
    }

    #[test]
    fn a_hard_hit_frees_a_guided_car_and_a_soft_one_does_not() {
        let (m, world) = (models(), World::default());
        for (speed, freed) in [(14.0, true), (1.2, false)] {
            let mut sim = Sim::default();
            sim.autos.push(auto(1, 0.2, -6.0, speed, Motion::Free));
            sim.autos.push(auto(2, 0.0, 0.0, 0.0, Motion::Guided));
            for _ in 0..240 {
                sim.autos[0].pedals.drive = 0.05;
                sim.step(&m, &world, Vec2::ZERO, DT);
            }
            assert_eq!(sim.autos[1].motion != Motion::Guided, freed, "at {speed}");
            assert_eq!(sim.hits.iter().any(|h| h.other == Some(id(2))), freed);
            assert!(sim.autos[0].car.closing(&m[0], &sim.autos[1].car, &m[0]).is_none_or(|c| c.0 < 1.0));
        }
    }

    #[test]
    fn a_car_is_not_pushed_into_a_wall() {
        let wall = Obb::new(Vec3::new(0.0, 1.0, 3.0), Vec3::new(8.0, 2.0, 0.5), 0.0, 0.0, Kind::Solid);
        let (m, world) = (models(), World::from_boxes(vec![wall]));
        let mut sim = Sim::default();
        sim.autos.push(auto(1, 0.3, -9.0, 13.0, Motion::Free));
        sim.autos.push(auto(2, 0.0, 0.0, 0.0, Motion::Still));
        for _ in 0..180 {
            sim.autos[0].pedals.drive = 0.6;
            sim.step(&m, &world, Vec2::ZERO, DT);
            let car = &sim.autos[1].car;
            let ahead = Vec2::new(car.yaw.sin(), car.yaw.cos());
            let met = world.rect_contact(flat(car.position), ahead, m[0].half() - 0.05, 0.5, 1.2);
            assert!(met.is_none(), "{met:?}");
        }
    }

    #[test]
    fn an_empty_car_coasts_after_a_dive_and_then_sleeps() {
        let (m, world) = (models(), World::default());
        let mut sim = Sim::default();
        for (n, coasting) in [(1, true), (2, false)] {
            let mut a = auto(n, n as f32 * 20.0, 0.0, 12.0, Motion::Free);
            a.coasting = coasting;
            sim.autos.push(a);
        }
        for _ in 0..360 {
            sim.step(&m, &world, Vec2::ZERO, DT);
        }
        let way = |sim: &Sim, i: usize| sim.autos[i].car.position.z;
        assert!(way(&sim, 0) > way(&sim, 1) * 1.5, "{} {}", way(&sim, 0), way(&sim, 1));
        assert_eq!(sim.autos[1].motion, Motion::Still);
    }

    #[test]
    fn a_car_is_climbed_carries_whoever_stands_on_it_and_throws_them_off_when_fast() {
        let (m, world) = (models(), World::default());
        let mut sim = Sim::default();
        let front = m[0].z[1];
        sim.autos.push(auto(1, 0.0, 0.0, 0.0, Motion::Still));
        sim.feet.push(foot(2, 0.0, front + 1.2, Vec2::NEG_Y * 1.9));
        (sim.feet[0].player, sim.feet[0].walker.yaw) = (true, std::f32::consts::PI);
        let run = |sim: &mut Sim, frames: usize| {
            for _ in 0..frames {
                let focus = flat(sim.feet[0].walker.position);
                sim.step(&m, &world, focus, DT);
            }
        };
        run(&mut sim, 60);
        let w = &sim.feet[0].walker;
        assert!(w.blocked && w.position.y == 0.0 && w.position.z > front + 0.2, "{}", w.position);
        assert!(w.ledge(Land::from(&world).with(&sim.tops)).is_some());
        sim.feet[0].jump = true;
        // Up on the bonnet, and by the windscreen to the roof.
        let mut top = 0.0f32;
        for _ in 0..240 {
            run(&mut sim, 1);
            top = top.max(sim.feet[0].walker.position.y);
            if sim.feet[0].walker.position.z < 0.0 {
                sim.feet[0].want = Vec2::ZERO;
            }
        }
        let y = sim.feet[0].walker.position.y;
        assert!(sim.feet[0].knocked.on_car && (y - top).abs() < 0.15 && y > m[0].size[1] * 0.85, "{y} of {top}");
        let before = sim.feet[0].walker.position.z - sim.autos[0].car.position.z;
        (sim.autos[0].motion, sim.autos[0].driven, sim.autos[0].car.velocity) = (Motion::Free, true, Vec2::Y * 4.0);
        run(&mut sim, 30);
        assert!(sim.autos[0].car.position.z > 1.0);
        let after = sim.feet[0].walker.position.z - sim.autos[0].car.position.z;
        assert!(sim.feet[0].knocked.on_car && (after - before).abs() < 0.2, "{before} {after}");
        sim.autos[0].car.velocity = Vec2::Y * 14.0;
        run(&mut sim, 2);
        assert!(sim.feet[0].knocked.limp && !sim.feet[0].knocked.on_car);
        assert!(sim.thrown.len() == 1 && sim.thrown[0].1 > 10.0, "it hurts once: {:?}", sim.thrown);
        sim.autos[0].car.velocity = Vec2::Y * 14.0;
        run(&mut sim, 150);
        assert!(sim.feet[0].walker.grounded && sim.feet[0].walker.position.y == 0.0, "{}", sim.feet[0].walker.position);
    }

    #[test]
    fn nobody_climbs_by_a_windscreen_through_a_ceiling() {
        let m = models();
        // Over the cabin only; there is room to stand on the bonnet, but not on the roof.
        let under = m[0].size[1] + HEIGHT - 0.3;
        let awning = Obb::new(Vec3::new(0.0, under + 0.1, -0.5), Vec3::new(6.0, 0.2, 3.6), 0.0, 0.0, Kind::Solid);
        for (world, up) in [(World::default(), true), (World::from_boxes(vec![awning]), false)] {
            let mut sim = Sim::default();
            sim.autos.push(auto(1, 0.0, 0.0, 0.0, Motion::Still));
            sim.feet.push(foot(2, 0.0, m[0].z[1] - 0.4, Vec2::NEG_Y * 1.9));
            sim.feet[0].player = true;
            sim.feet[0].walker.position.y = m[0].roof.at(m[0].size[2] / 2.0 - 0.4);
            let mut top = 0.0f32;
            for _ in 0..180 {
                let focus = flat(sim.feet[0].walker.position);
                sim.step(&m, &world, focus, DT);
                let at = sim.feet[0].walker.position;
                top = top.max(at.y);
                let beneath = at.z < 1.3 && at.z > -2.3 && !up;
                assert!(!beneath || at.y + HEIGHT < under + 0.02, "the head is in it: {at}");
            }
            assert_eq!(top > m[0].size[1] * 0.85, up, "{top}");
        }
    }

    /// The owner's rule: automatic runs draw 30 frames a second, and nothing in the game may notice.
    #[test]
    fn driving_is_the_same_at_30_and_120_frames_a_second() {
        let m = models();
        let wall = Obb::new(Vec3::new(6.0, 2.0, 70.0), Vec3::new(8.0, 4.0, 1.0), 0.4, 0.0, Kind::Solid);
        let world = World::from_boxes(vec![wall]);
        let run = |fps: u32| {
            let mut sim = Sim::default();
            sim.autos.push(auto(1, 0.0, 0.0, 0.0, Motion::Free));
            sim.autos.push(auto(2, 1.0, 25.0, 0.0, Motion::Still));
            sim.feet.push(foot(3, 6.0, 30.0, Vec2::new(-1.2, 0.3)));
            let (mut hits, mut trace) = (0, Vec::new());
            for frame in 0..fps * 8 {
                // The hands change their mind ten times a second.
                let t = frame * 10 / fps;
                sim.autos[0].driven = true;
                sim.autos[0].pedals = Pedals {
                    drive: if t < 55 { 1.0 } else { -0.7 },
                    steer: [0.0, 0.0, 0.0, 0.0, 0.25, 0.0, -0.3, 0.5, 0.2][t as usize / 9 % 9],
                    handbrake: (62..66).contains(&t),
                };
                sim.step(&m, &world, Vec2::ZERO, 1.0 / fps as f32);
                hits += std::mem::take(&mut sim.hits).len();
                if (frame + 1).is_multiple_of(fps / 2) {
                    let c = &sim.autos[0].car;
                    trace.push((c.position, c.yaw, c.velocity, sim.autos[1].car.position, sim.feet[0].walker.position));
                }
            }
            (hits > 0, trace)
        };
        let (slow, fast) = (run(30), run(120));
        assert!(slow.0, "the run must touch something to be worth anything");
        assert!(slow.1.iter().any(|t| t.2.length() > 6.0));
        assert_eq!(slow, fast);
        assert_eq!(slow, run(60));
    }

    #[test]
    fn a_whole_city_of_bodies_stays_apart_and_is_quick() {
        let m = models();
        let mut boxes = Vec::new();
        for i in -12..12 {
            for k in -12..12 {
                let c = Vec3::new(i as f32 * 24.0 + 12.0, 4.0, k as f32 * 24.0 + 12.0);
                boxes.push(Obb::new(c, Vec3::new(9.0, 8.0, 9.0), 0.0, 0.0, Kind::Solid));
            }
        }
        let world = World::from_boxes(boxes);
        let mut sim = Sim::default();
        for n in 0..80u32 {
            let mut a = auto(n + 1, (n % 10) as f32 * 24.0 - 120.0, (n / 10) as f32 * 24.0 - 96.0, 8.0, Motion::Free);
            a.pedals = Pedals { drive: 0.4, ..Default::default() };
            sim.autos.push(a);
        }
        for n in 0..150u32 {
            let way = Vec2::from_angle(n as f32) * 1.4;
            sim.feet.push(foot(n + 100, (n % 15) as f32 * 12.0 - 93.0, (n / 15) as f32 * 24.0 - 108.0, way));
        }
        let began = oc_platform::time::Instant::now();
        for _ in 0..240 {
            sim.step(&m, &world, Vec2::ZERO, DT);
        }
        println!("{:.2} ms a frame for 80 driven cars and 150 walkers", began.elapsed().as_secs_f32() * 1000.0 / 240.0);
        for f in &sim.feet {
            assert!(f.walker.position.is_finite());
            assert!(world.slide(flat(f.walker.position), RADIUS - 0.05, 0.4, 1.7).1.is_none(), "{:?}", f.walker.position);
        }
    }
}
