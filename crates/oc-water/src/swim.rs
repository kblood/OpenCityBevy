//! A person in deep water: swimming, tiring, diving, breath, and climbing out. Fixed steps of [`STEP`] seconds.

use crate::water::{Sea, WayOut, bottom, bounds, flat, hold, push_out, slabs, smooth, way_out};
use glam::{Vec2, Vec3};

pub const STEP: f32 = 1.0 / 60.0;
/// In water deeper than this a person swims; with less than the second they stand up again.
pub const SWIMS: f32 = 1.30;
const STANDS: f32 = 1.12;
/// How far the feet hang under the surface while treading water. The head is out.
pub const TREAD: f32 = 1.46;
/// Seconds a full breath lasts, and how fast lungs and arms recover.
const BREATH: f32 = 32.0;
const GASP: f32 = 4.0;
/// So many seconds before the end one begins to feel it.
const SHORT: f32 = 11.0;
const SPRINT: f32 = 26.0;
const LONG_SWIM: f32 = 300.0;
const REST: f32 = 40.0;
/// Health a second once the breath is gone.
const DROWNS: f32 = 8.0;
const RADIUS: f32 = 0.32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Way {
    /// Head out of the water.
    #[default]
    Surface,
    Under,
    /// Up a ladder or over an edge.
    Climb,
}

/// What the person wants. `way` is a direction on the ground, up to length 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    pub way: Vec2,
    pub sprint: bool,
    pub dive: bool,
    pub rise: bool,
    /// Take hold of an edge or a ladder.
    pub climb: bool,
    /// Up or down while swimming ahead under water, -1 to 1.
    pub tilt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Dived,
    /// Back at the air; `true` after a long time under.
    Surfaced(bool),
    /// So much harm from lack of air. Comes twice a second.
    Drowning(f32),
    Climbs(WayOut),
    /// On solid ground: the walk goes on.
    Out,
}

/// A boat seen from above, for whoever swims against it or under it.
#[derive(Clone, Copy, Debug)]
pub struct Hull {
    pub at: Vec2,
    pub side: Vec2,
    pub ahead: Vec2,
    pub half: Vec2,
    pub low: f32,
    pub high: f32,
    pub velocity: Vec2,
}
impl Hull {
    /// Where a point lies: to the side, ahead.
    pub fn local(&self, p: Vec2) -> Vec2 {
        Vec2::new((p - self.at).dot(self.side), (p - self.at).dot(self.ahead))
    }
    fn over(&self, p: Vec2) -> bool {
        self.local(p).abs().cmplt(self.half).all()
    }
    /// The way out for a round thing at `p` that overlaps it.
    pub fn push(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        let q = self.local(p);
        let over = self.half + radius - q.abs();
        if over.x <= 0.0 || over.y <= 0.0 {
            return None;
        }
        Some(if over.x < over.y { self.side * over.x * q.x.signum() } else { self.ahead * over.y * q.y.signum() })
    }
}

/// The state of a swimmer. While a person has it, its owner moves the body and weapons stay away.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug)]
pub struct Swimmer {
    pub way: Way,
    /// 1 full lungs, 0 none.
    pub breath: f32,
    /// 1 rested, 0 tired; a tired swimmer is slow but does not sink.
    pub strength: f32,
    pub velocity: Vec3,
    /// How far the body leans forward: 0 upright, about 1.4 flat on the water, more is head down.
    pub lean: f32,
    /// The stroke, 0 to 1 and round again, and how hard it is, 0 (treading) to 1.
    pub stroke: f32,
    pub effort: f32,
    /// How many times as long as with bare lungs a breath lasts: more than 1 with a tank.
    pub air: f32,
    /// How many times as fast as with bare feet.
    pub fins: f32,
    /// Went under by falling, not by choice: comes up without being asked.
    pub(crate) fell: bool,
    pub(crate) climb: Option<(WayOut, Vec3, f32)>,
    pub(crate) lack: f32,
    pub(crate) owed: f32,
}
impl Default for Swimmer {
    fn default() -> Swimmer {
        Swimmer {
            way: Way::Surface,
            breath: 1.0,
            strength: 1.0,
            velocity: Vec3::ZERO,
            lean: 0.0,
            stroke: 0.0,
            effort: 0.0,
            air: 1.0,
            fins: 1.0,
            fell: false,
            climb: None,
            lack: 0.0,
            owed: 0.0,
        }
    }
}

fn towards(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

/// Whether a person whose feet are at `at` has to swim.
pub fn must_swim(sea: &Sea, at: Vec3) -> bool {
    sea.surface(flat(at)).is_some_and(|s| s.height - at.y.max(bottom(flat(at))) > SWIMS)
}

/// How much slower one walks in water up to `depth` metres deep.
pub fn wading(depth: f32) -> f32 {
    1.0 - 0.6 * smooth(0.15, 1.1, depth)
}

impl Swimmer {
    /// Somebody who has just come into the water with this velocity.
    pub fn new(velocity: Vec3) -> Swimmer {
        let under = velocity.y < -4.0;
        Swimmer { velocity, way: if under { Way::Under } else { Way::Surface }, fell: under, ..Default::default() }
    }

    /// Moves on by `dt`, in steps of [`STEP`]; what is left of a step waits for the next call.
    pub fn advance(&mut self, at: &mut Vec3, yaw: &mut f32, wish: &Wish, sea: &Sea, hulls: &[Hull], dt: f32, news: &mut Vec<News>) {
        self.owed += dt;
        while self.owed > STEP - 1e-6 {
            self.owed -= STEP;
            self.step(at, yaw, wish, sea, hulls, news);
            if news.last() == Some(&News::Out) {
                return;
            }
        }
    }

    fn step(&mut self, at: &mut Vec3, yaw: &mut f32, wish: &Wish, sea: &Sea, hulls: &[Hull], news: &mut Vec<News>) {
        let dt = STEP;
        if self.climb.is_some() {
            return self.go_up(at, yaw, news);
        }
        let p = flat(*at);
        let Some(top) = sea.surface(p) else { return news.push(News::Out) };
        let bed = bottom(p);
        let under = self.way == Way::Under;
        if !under && top.height - bed < STANDS && !wish.dive {
            at.y = at.y.max(bed);
            return news.push(News::Out);
        }
        if wish.climb
            && !under
            && let Some(edge) = hold(p)
        {
            self.climb = Some((edge, *at, 0.0));
            (self.way, self.velocity) = (Way::Climb, Vec3::ZERO);
            return news.push(News::Climbs(edge));
        }

        // ---- strength and stroke
        let way = wish.way.clamp_length_max(1.0);
        let effort = way.length();
        let sprint = wish.sprint && effort > 0.1 && self.strength > 0.02;
        let use_up = if sprint { 1.0 / SPRINT } else { effort / LONG_SWIM };
        self.strength = (self.strength + if effort < 0.1 { dt / REST } else { -use_up * dt }).clamp(0.0, 1.0);
        let fresh = 0.55 + 0.45 * smooth(0.0, 0.3, self.strength);
        let speed = if sprint { 2.05 } else { 1.2 } * fresh * if under { 1.1 * self.fins } else { 0.5 + 0.5 * self.fins };
        self.effort = towards(self.effort, effort * if sprint { 1.0 } else { 0.6 }, 4.0, dt);
        self.stroke = (self.stroke + (0.42 + 0.55 * self.effort) * dt).fract();

        // ---- level
        let goal = way * speed;
        let grip = if under { 2.4 } else { 3.2 };
        self.velocity.x = towards(self.velocity.x, goal.x, grip, dt);
        self.velocity.z = towards(self.velocity.z, goal.y, grip, dt);
        if effort > 0.1 {
            let turn = (way.x.atan2(way.y) - *yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            *yaw += turn * (1.0 - (-5.0 * dt).exp());
        }

        // ---- up and down
        let mut lean = 1.32 * smooth(0.15, 0.6, effort);
        self.fell &= under && !wish.dive;
        if under {
            // Clothes full of air bring up whoever fell in, faster than a diver swims.
            let (lift, catches) = if self.fell { (2.0, 4.5) } else { (1.35, 3.0) };
            let own = if wish.dive { -1.25 } else { 0.0 } + if wish.rise || self.fell { lift } else { 0.0 };
            // Lungs lift a little; the look steers while swimming ahead.
            let rises = if own != 0.0 { own } else { 0.12 + wish.tilt * speed * effort };
            self.velocity.y = towards(self.velocity.y, rises, catches, dt);
            lean += (-self.velocity.y * 0.45).clamp(-0.6, 0.9) * if own < 0.0 || effort > 0.1 { 1.0 } else { 0.0 };
            at.y += self.velocity.y * dt;
            // Whoever falls goes down first, however deep they were when it was noticed.
            if at.y > top.height - TREAD && !wish.dive && !(self.fell && self.velocity.y < 0.0) {
                self.way = Way::Surface;
                news.push(News::Surfaced(self.breath < 0.45));
            }
        } else {
            let float = top.height - TREAD + 0.12 * self.effort + 0.03 * (self.stroke * std::f32::consts::TAU).sin();
            let lift = 24.0 * (float - at.y) - 8.5 * (self.velocity.y - top.rise);
            self.velocity.y += lift * dt;
            at.y += self.velocity.y * dt;
            if wish.dive {
                self.way = Way::Under;
                self.velocity.y = -1.0;
                news.push(News::Dived);
            }
        }
        self.lean = towards(self.lean, lean, 4.0, dt);
        // Somebody lying flat can be nearer to the ground than their feet.
        let lies = 0.05 - 0.75 * smooth(0.3, 1.2, self.lean);
        // What they are nearly over carries them, and lifts them the rest of the way.
        let chest = at.y + 0.95;
        let below = |h: &&Hull| h.high < chest + 0.3 && h.over(p);
        let upon = hulls.iter().filter(below).map(|h| h.high).fold(f32::MIN, f32::max) + lies;
        let floor = (bed + lies).max(upon.min(at.y + 2.0 * dt));
        if at.y < floor {
            (at.y, self.velocity.y) = (floor, self.velocity.y.max(0.0));
        }

        // ---- solids: walls, boats, and what floats overhead
        let mut q = p + flat(self.velocity) * dt;
        let (low, high) = (at.y + 0.95, at.y + 1.7);
        let roof = slabs(p).filter(|s| s.over(p, 0.1)).map(|s| s.low.y);
        let keels = hulls.iter().filter(|h| h.over(p)).map(|h| h.low);
        if let Some(roof) = roof.chain(keels).filter(|y| *y > at.y + 1.2).min_by(f32::total_cmp)
            && high > roof - 0.02
        {
            (at.y, self.velocity.y) = (roof - 1.73, self.velocity.y.min(0.0));
            self.way = Way::Under;
        } else {
            let (kept, hit) = push_out(bounds(q, RADIUS), RADIUS, low, high);
            q = kept;
            if let Some(n) = hit {
                let into = flat(self.velocity).dot(n).min(0.0);
                self.velocity -= Vec3::new(n.x, 0.0, n.y) * into;
            }
            for h in hulls.iter().filter(|h| h.high > low && h.low < high && !(h.high < chest + 0.3 && h.over(p))) {
                if let Some(push) = h.push(q, RADIUS) {
                    q += push;
                    // A diver ducks under what is only in the way of their head, such as the top of a doorway.
                    if under && effort > 0.1 && !wish.rise && h.low > chest {
                        self.velocity.y = self.velocity.y.min(-0.8);
                    }
                }
            }
        }
        // A cliff is not swum up along its foot: they slide along it.
        if under && bottom(q) + lies > at.y + 2.5 * dt {
            let up =
                Vec2::new(bottom(q + Vec2::X * 0.5) - bottom(q - Vec2::X * 0.5), bottom(q + Vec2::Y * 0.5) - bottom(q - Vec2::Y * 0.5));
            let up = up.normalize_or_zero();
            q -= up * (q - p).dot(up).max(0.0);
            self.velocity -= Vec3::new(up.x, 0.0, up.y) * flat(self.velocity).dot(up).max(0.0);
        }
        (at.x, at.z) = (q.x, q.y);

        // ---- air
        if self.way == Way::Under {
            self.breath = (self.breath - dt / (BREATH * self.air) * if sprint { 1.6 } else { 1.0 }).max(0.0);
            if self.breath == 0.0 {
                self.lack += dt;
                if self.lack >= 0.5 {
                    self.lack -= 0.5;
                    news.push(News::Drowning(DROWNS * 0.5));
                }
            }
        } else {
            self.breath = (self.breath + dt / GASP).min(1.0);
            self.lack = 0.0;
        }
    }

    /// Up the ladder, then over the edge.
    fn go_up(&mut self, at: &mut Vec3, yaw: &mut f32, news: &mut Vec<News>) {
        let Some((edge, from, t)) = &mut self.climb else { return };
        *t += STEP;
        let hang = edge.land.y - 1.15;
        let up = ((hang - from.y).max(0.0) / 1.15).max(0.25);
        let foot = Vec3::new(edge.water.x, hang.max(from.y), edge.water.y);
        let way = flat(edge.land) - edge.water;
        *yaw = way.x.atan2(way.y);
        self.lean = towards(self.lean, 0.0, 8.0, STEP);
        self.stroke = (self.stroke + 0.8 * STEP).fract();
        self.breath = (self.breath + STEP / GASP).min(1.0);
        if *t < up {
            let part = *t / up;
            let side = flat(*from).lerp(edge.water, (part * 2.5).min(1.0));
            *at = Vec3::new(side.x, from.y + (foot.y - from.y) * part, side.y);
        } else {
            let part = ((*t - up) / 0.9).min(1.0);
            // First up, then forward.
            let rise = smooth(0.0, 0.7, part);
            let over = smooth(0.35, 1.0, part);
            let side = edge.water.lerp(flat(edge.land), over);
            *at = Vec3::new(side.x, foot.y + (edge.land.y - foot.y) * rise, side.y);
            if part >= 1.0 {
                *at = edge.land;
                news.push(News::Out);
            }
        }
    }

    /// The edge or ladder they climb during [`Way::Climb`]; `land` is where the feet will stand.
    /// 0 while there is air enough, 1 with none left. It is about the last seconds, however long the breath lasts.
    pub fn want(&self) -> f32 {
        (1.0 - self.breath * BREATH * self.air / SHORT).clamp(0.0, 1.0)
    }

    /// Seconds until the air is gone, for who does not hurry.
    pub fn left(&self) -> f32 {
        self.breath * BREATH * self.air
    }

    pub fn climbs(&self) -> Option<WayOut> {
        self.climb.map(|c| c.0)
    }
}

/// What somebody does who is led by a mission: goes its way, and out where that leads past an edge. Without a way they go ashore if
/// that is near, and wait in the water if not.
pub fn led(at: Vec3, way: Vec2, hurry: bool) -> Wish {
    let p = flat(at);
    if way != Vec2::ZERO {
        Wish { way, sprint: hurry, rise: true, climb: hold(p).is_some(), ..Default::default() }
    } else if way_out(p).is_some_and(|out| out.water.distance(p) < 25.0) {
        escape(at)
    } else {
        Wish { rise: true, ..Default::default() }
    }
}

/// What somebody does who fell in and is no swimmer by choice: to the nearest way out, and out.
pub fn escape(at: Vec3) -> Wish {
    let p = flat(at);
    let Some(out) = way_out(p) else { return Wish::default() };
    let to = out.water - p;
    // Along the wall to the ladder, and round what stands in between.
    let way = to.normalize_or(flat(out.land) - out.water);
    // Any edge on the way will do, such as a jetty in front of the bank.
    Wish { way, rise: true, climb: to.length() < 1.1 || hold(p).is_some(), ..Default::default() }
}
