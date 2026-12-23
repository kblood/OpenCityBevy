//! Everybody in the water together: who is there now, one step of time, and the picture.
//!
//! Bounds: 5 schools on the reef with 74 fish and 35 others, 3 schools and 4 others in the open water, 2 manatees, 3 whales, 14 on
//! the beach, 9 flying fish.

use crate::{
    batch::Batch,
    beach::Beach,
    body::{Pose, Shapes},
    geo::{Luck, ahead, flat, lift, smooth},
    kinds::Kind::{self, *},
    loner::{Loner, Mind},
    places::{MANATEES, MANATEES_ROUND, REEF, REEF_ROUND, SEA, by_the_water, level},
    reef::Reef,
    roam::Roam,
    school::{Fish, SHADED, School},
    senses::{Senses, THREATS, Threat, Told, threats},
    whales::{Beast, Pod},
};
use glam::{Vec2, Vec3};

const STEP: f32 = 1.0 / 30.0;
/// After a long frame the rest is forgotten.
const STEPS: usize = 3;
/// In town only the whales' clock goes on, in steps of so many seconds.
const ASLEEP: f32 = 0.25;
/// The reef's people are there from here on, and gone from there.
const REEF_NEAR: (f32, f32) = (95.0, 120.0);
const COVE_NEAR: (f32, f32) = (80.0, 100.0);
/// Under water nothing is seen farther than this.
const MURK: f32 = 40.0;
/// Where the turtle in the net lies, from the reef's middle.
const NET: Vec2 = Vec2::new(-23.0, 9.5);

/// Somebody the camera could be pointed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sighted {
    pub kind: Kind,
    pub at: Vec3,
    pub far: f32,
}

/// Anybody in the water. How they are held costs something and is asked only for those in sight.
#[derive(Clone, Copy)]
enum One<'a> {
    Fish(Kind, &'a Fish),
    Loner(&'a Loner),
    Whale(&'a Beast),
}
impl One<'_> {
    fn kind(&self) -> Kind {
        match self {
            One::Fish(kind, _) => *kind,
            One::Loner(l) => l.kind,
            One::Whale(_) => Whale,
        }
    }
    fn at(&self) -> Vec3 {
        match self {
            One::Fish(_, f) => f.at,
            One::Loner(l) => l.at,
            One::Whale(b) => b.at,
        }
    }
    fn size(&self) -> f32 {
        match self {
            One::Fish(_, f) => f.size,
            One::Loner(l) => l.size,
            One::Whale(b) => b.size,
        }
    }
    fn yaw(&self) -> f32 {
        match self {
            One::Fish(_, f) => f.yaw,
            One::Loner(l) => l.yaw,
            One::Whale(b) => b.yaw,
        }
    }
    fn pose(&self) -> Pose {
        match self {
            One::Fish(_, f) => f.pose(),
            One::Loner(l) => l.pose(),
            One::Whale(b) => b.pose(),
        }
    }
}

/// A thick rod that stops people and boats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulk {
    pub from: Vec3,
    pub to: Vec3,
    pub round: f32,
    /// A whale does not give way; it moves others.
    pub heavy: bool,
}

pub struct Life {
    pub pod: Pod,
    pub schools: Vec<School>,
    pub reef: Vec<Loner>,
    pub cove: Vec<Loner>,
    pub roam: Roam,
    pub beach: Beach,
    /// The turtle is in an old net today.
    pub turtle_netted: bool,
    /// So many steps so far: without a new one the picture is still good.
    pub steps: u32,
    threats: Vec<Threat>,
    left: f32,
    warned: f32,
    crackle: f32,
    luck: Luck,
}

impl Life {
    pub fn new(seed: u64) -> Life {
        let mut luck = Luck(seed);
        Life {
            pod: Pod::new(Luck(luck.roll())),
            schools: Vec::new(),
            reef: Vec::new(),
            cove: Vec::new(),
            roam: Roam::new(Luck(luck.roll())),
            beach: Beach::default(),
            turtle_netted: false,
            steps: 0,
            threats: Vec::with_capacity(THREATS),
            left: 0.0,
            warned: 0.0,
            crackle: 0.0,
            luck,
        }
    }

    /// Everything goes on by a frame.
    pub fn advance(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        if !by_the_water(s.eye.at) {
            self.sleep(s, dt, told);
            return;
        }
        self.left = (self.left + dt).min(STEP * STEPS as f32);
        while self.left >= STEP {
            self.left -= STEP;
            self.step(s, STEP, told);
            self.steps = self.steps.wrapping_add(1);
        }
    }

    /// Nobody is near the water: everybody but the whales is gone.
    fn sleep(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        self.beach.settle(s);
        self.left += dt;
        if self.left > ASLEEP {
            let dt = std::mem::take(&mut self.left).min(1.0);
            self.pod.step(s, dt, told);
        }
        if !self.reef.is_empty() || !self.cove.is_empty() || !self.roam.schools.is_empty() || !self.roam.singles.is_empty() {
            self.schools.clear();
            self.reef.clear();
            self.cove.clear();
            self.roam = Roam::new(Luck(self.luck.roll()));
        }
    }

    fn step(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        self.pod.step(s, dt, told);
        self.beach.settle(s);
        threats(s, &mut self.threats);
        let away = s.away(REEF);
        if self.reef.is_empty() && away < REEF_NEAR.0 {
            self.people_the_reef(s);
        } else if !self.reef.is_empty() && away > REEF_NEAR.1 {
            self.reef.clear();
            self.schools.clear();
        }
        let away = s.away(MANATEES);
        if self.cove.is_empty() && away < COVE_NEAR.0 && s.deep(MANATEES, 2.0) {
            for i in 0..2 {
                let at = MANATEES + Vec2::new(4.0, 6.0) * (i as f32 * 2.0 - 1.0);
                let home = lift(MANATEES, SEA - 2.6);
                let mut one = Loner::new(Manatee, home, MANATEES_ROUND - 3.0, Luck(self.luck.roll()));
                (one.at, one.size) = (lift(at, SEA - 2.6), 3.2 - 0.5 * i as f32);
                self.cove.push(one);
            }
        } else if away > COVE_NEAR.1 {
            self.cove.clear();
        }
        self.warned -= dt;
        let rushes =
            |h: &crate::senses::Hull| h.player && h.velocity.length() > 6.0 && flat(h.at).distance(MANATEES) < MANATEES_ROUND + 6.0;
        if self.warned < 0.0 && !self.cove.is_empty() && s.hulls.iter().any(rushes) {
            self.warned = 60.0;
            told.speak(
                "Harbour radio",
                "To whoever is racing behind the mole: the grey rocks in front of you are manatees. Dead slow, please.",
                6.0,
            );
        }

        // Two of the others frighten the small ones too.
        for hunter in self.reef.iter().filter(|l| matches!(l.kind, ReefShark | Barracuda)) {
            if self.threats.len() < THREATS {
                self.threats.push(Threat { at: hunter.at, reach: 1.8 + hunter.size * 0.3, calm: true });
            }
        }
        for k in &mut self.schools {
            k.step(s, &self.threats, dt);
        }
        for one in self.reef.iter_mut().chain(&mut self.cove).chain(&mut self.beach.all) {
            one.step(s, &self.threats, dt, told);
        }
        self.roam.step(s, &self.threats, dt, told);

        // A live reef is not silent: it crackles like a fire.
        self.crackle -= dt;
        if self.crackle < 0.0 && s.under() && s.away(REEF) < REEF_ROUND {
            self.crackle = 2.6;
            let near = REEF + (flat(s.eye.at) - REEF) * 0.5;
            told.sound("reef_crackle", lift(near, s.floor(near) + 0.5), 0.7, self.luck.between(0.94, 1.06));
        }
    }

    fn people_the_reef(&mut self, s: &Senses) {
        let r = s.reef;
        if r.rocks.is_empty() {
            return;
        }
        let mut luck = Luck(0x9EEF ^ (u64::from(s.day) << 20));
        let mut seed = || Luck(luck.roll());
        // Two clouds of damsels and two of anthias, each over its own rock, and at night the squid.
        for (i, (kind, count)) in [(Anthias, 20), (Damsel, 15), (Anthias, 16), (Damsel, 14)].into_iter().enumerate() {
            let rock = &r.rocks[[0, 1, 4, 3][i]];
            let mut k = School::new(kind, count, lift(rock.at, rock.top + 1.2), rock.at, 3.2, seed());
            k.height = 0.2;
            self.schools.push(k);
        }
        if s.night() {
            let at = REEF + Vec2::new(2.0, 9.0);
            self.schools.push(School::new(Squid, 9, lift(at, s.floor(at) + 3.5), at, 16.0, seed()));
        }
        let rock = |i: usize, over: f32| lift(r.rocks[i].at, r.rocks[i].top + over);
        let mut add = |kind: Kind, home: Vec3, round: f32| self.reef.push(Loner::new(kind, home, round, seed()));
        for (kind, i, over, round) in [
            (Angel, 0, 0.9, 6.0),
            (Angel, 0, 1.1, 6.0),
            (Angel, 4, 0.8, 7.0),
            (Wrasse, 1, 0.7, 10.0),
            (Wrasse, 3, 0.7, 10.0),
            (Grouper, 2, 0.6, 8.0),
            (Grouper, 3, 0.6, 9.0),
            (Barracuda, 1, 2.0, 15.0),
            (Barracuda, 3, 2.0, 15.0),
            (ReefShark, 5, 1.5, 27.0),
            (ReefShark, 8, 1.5, 30.0),
            (Turtle, 0, 1.5, 20.0),
        ] {
            add(kind, rock(i, over), round);
        }
        let on = |p: Vec2, over: f32| lift(p, s.floor(p) + over);
        // The old one lives in the bay between the greatest rocks.
        add(Landlord, on(REEF + Vec2::new(-3.5, 8.0), 1.2), 8.0);
        for i in [0, 1] {
            if let Some(p) = r.seats.get(i * 3 + 1) {
                add(Octopus, *p, 5.0);
            }
        }
        for (i, kind) in [Ray, Ray, Flounder, Crab, Crab, Starfish, Starfish, Starfish].into_iter().enumerate() {
            if let Some(p) = r.sand.get(i * 3) {
                add(kind, on(*p, 0.0), 12.0_f32.min(if kind == Crab { 3.5 } else { 12.0 }));
            }
        }
        for p in r.fans.iter().step_by(5).take(3) {
            add(Seahorse, *p + Vec3::new(0.24, 0.32, 0.1), 0.0);
        }
        for i in 0..3 {
            let at = REEF + ahead(i as f32 * 2.1 + 0.4) * 24.0;
            add(Jelly, on(at, 3.4), 9.0);
        }
        for (i, h) in r.holes.iter().enumerate() {
            if i < 3 {
                self.reef.push(Loner::moray(h.at, h.yaw, seed()));
            } else if i < 6 {
                let p = flat(h.at) + ahead(h.yaw) * 0.45;
                self.reef.push(Loner::new(Lobster, lift(p, s.floor(p)), 3.0, seed()));
            }
        }
        if self.turtle_netted {
            self.catch(true, s);
        }
    }

    /// Puts the turtle into the net or out of it.
    pub fn catch(&mut self, netted: bool, s: &Senses) {
        self.turtle_netted = netted;
        if let Some(t) = self.reef.iter_mut().find(|l| l.kind == Turtle) {
            t.netted = netted;
            if netted {
                let p = REEF + NET;
                t.at = lift(p, s.floor(p) + 0.55);
            } else {
                // Off, and up for a deep breath first.
                (t.mind, t.effort) = (Mind::Breathe(5.0), 1.2);
            }
        }
    }
    /// Who is in a net now, and where to swim to.
    pub fn in_need(&self) -> Option<(Kind, Vec3)> {
        if let Some(w) = self.pod.netted() {
            return Some((Whale, w.at));
        }
        let turtle = self.reef.iter().find(|l| l.kind == Turtle).map(|t| t.at);
        self.turtle_netted.then(|| (Turtle, turtle.unwrap_or(lift(REEF + NET, -8.2))))
    }

    /// Everybody who lives alone or is one of a school.
    fn all(&self) -> impl Iterator<Item = One<'_>> {
        let schools = self.schools.iter().chain(&self.roam.schools);
        let fish = schools.flat_map(|k| k.fish.iter().map(|f| One::Fish(k.kind, f)));
        let ones = self.reef.iter().chain(&self.cove).chain(&self.roam.singles).chain(&self.beach.all).map(One::Loner);
        ones.chain(self.pod.beasts.iter().map(One::Whale)).chain(fish)
    }

    /// The best thing in the middle of the picture, up to a distance for small ones; whales are seen from farther.
    pub fn sight(&self, s: &Senses, most: f32, wanted: &dyn Fn(Kind) -> bool) -> Option<Sighted> {
        let eye = &s.eye;
        let seen = self.all().filter(|one| wanted(one.kind())).filter_map(|one| {
            let (kind, at, size) = (one.kind(), one.at(), one.size());
            let to = at - eye.at;
            let far = to.length();
            let reach = if kind == Whale { 70.0 } else { most.min(4.0 + size * 9.0) };
            let straight = to.dot(eye.forward) / far.max(0.01);
            // A big one may be off the middle, but not outside the frame.
            let wide = 0.9 - (size / far.max(1.0)).min(0.06);
            (far < reach && straight > wide).then_some((Sighted { kind, at, far }, straight - far / reach * 0.08))
        });
        let mut seen: Vec<(Sighted, f32)> = seen.collect();
        seen.sort_by(|a, b| b.1.total_cmp(&a.1));
        // Not through a rock. A few rays at most, for this is asked in every frame.
        seen.into_iter().map(|s| s.0).take(4).find(|one| (s.open)(eye.at, one.at))
    }
    /// The nearest one of a kind, for scripts.
    pub fn nearest(&self, kind: Kind, to: Vec3) -> Option<Vec3> {
        let flyers = self.roam.flyers.iter().filter(|_| kind == FlyingFish).map(|f| f.at);
        let all = self.all().filter(|one| one.kind() == kind).map(|one| one.at()).chain(flyers);
        all.min_by(|a, b| a.distance_squared(to).total_cmp(&b.distance_squared(to)))
    }

    /// What of them stops others.
    pub fn bulk(&self, near: Vec3) -> impl Iterator<Item = Bulk> + '_ {
        let rod = |l: &Loner| {
            let way = lift(ahead(l.yaw), 0.0) * l.size;
            Bulk { from: l.at - way * 0.2, to: l.at + way * 0.32, round: l.size * 0.15, heavy: false }
        };
        let big = |l: &&Loner| matches!(l.kind, Manatee | Landlord | ReefShark | Turtle);
        let whales = self.pod.beasts.iter().map(|b| {
            let (from, to, round) = b.trunk();
            Bulk { from, to, round, heavy: true }
        });
        let all = whales.chain(self.cove.iter().chain(&self.reef).filter(big).map(rod));
        all.filter(move |b| b.from.distance(near) < b.round + b.from.distance(b.to) + 14.0)
    }

    /// Where somebody in the water ends up who is at `p`: outside of rocks and big animals.
    pub fn keep_out(reef: &Reef, bulks: &[Bulk], p: Vec3, round: f32) -> Vec3 {
        let mut p = p;
        for b in bulks {
            let way = b.to - b.from;
            let on = b.from + way * ((p - b.from).dot(way) / way.length_squared().max(1e-4)).clamp(0.0, 1.0);
            let (d, room) = (p - on, b.round + round);
            if d.length_squared() < room * room {
                p = on + d.normalize_or(Vec3::Y) * room;
            }
        }
        // The rock has the last word: no animal presses anybody into it.
        for r in &reef.rocks {
            let solid = r.solid();
            let local = solid.axes.transpose() * (p - solid.centre);
            let over = solid.half + Vec3::splat(round) - local.abs();
            if over.min_element() > 0.0 {
                // The shortest way out, but never down.
                let up = over.y + if local.y < 0.0 { 1e3 } else { 0.0 };
                let out = if up < over.x.min(over.z) {
                    Vec3::Y * over.y
                } else if over.x < over.z {
                    Vec3::X * over.x * local.x.signum()
                } else {
                    Vec3::Z * over.z * local.z.signum()
                };
                p += solid.axes * out;
            }
        }
        p
    }

    pub fn draw(&self, shapes: &Shapes, s: &Senses, out: &mut Batch) {
        let (eye, under) = (&s.eye, s.under());
        for one in self.all() {
            let (kind, at, size) = (one.kind(), one.at(), one.size());
            let most = if under { kind.facts().far.min(MURK) } else { kind.facts().far };
            let Some(far) = eye.sees(at, size * 0.6 + 0.2, most) else { continue };
            let p = flat(at);
            // From above one sees what is out of the water, or hardly under it, or in the shallows.
            let top = level(p);
            // Whoever is deeper than that is not in the shallows: no need to ask for the bed.
            // A whale's tail stands out of the water while its middle is far down, but not when it is deeper than that.
            let reach = if kind == Whale { 0.7 * size } else { 0.5 };
            let shown = under || at.y > top - reach || at.y > top - 1.8 && (s.bed)(p) > top - 1.6;
            let shadow = if under { None } else { shade(kind, size, top - at.y, far) };
            if !shown && shadow.is_none() {
                continue;
            }
            if shown {
                out.body(kind, shapes.of(kind, size, far), &one.pose());
            }
            if let Some(half) = shadow {
                out.blob(lift(p, (s.swell)(p) + 0.05), ahead(one.yaw()), half);
            }
        }
        for f in &self.roam.flyers {
            if let Some(far) = eye.sees(f.at, f.size, FlyingFish.facts().far) {
                out.body(FlyingFish, shapes.of(FlyingFish, f.size, far), &f.pose());
            }
        }
        self.boils(shapes, s, under, out);
        self.nets(s, out);
    }

    fn boils(&self, shapes: &Shapes, s: &Senses, under: bool, out: &mut Batch) {
        for b in &self.roam.boils {
            let top = (s.swell)(b.at);
            let Some(far) = s.eye.sees(lift(b.at, top), 3.0, if under { MURK } else { 130.0 }) else { continue };
            for (at, yaw, pitch) in b.leapers() {
                let turn = crate::geo::facing(yaw, pitch, 0.0);
                let size = b.kind.facts().length.1 * 1.15;
                out.body(
                    b.kind,
                    shapes.of(b.kind, size, far),
                    &Pose { at: at + Vec3::Y * top, turn, size, phase: b.since * 30.0, ..Pose::default() },
                );
            }
            // Flecks of white that come and go.
            let white = b.white();
            for i in 0..16u64 {
                let mut luck = Luck(i * 77 + (b.since * 5.0 + i as f32 * 0.21) as u64 * 1009);
                let p = b.at + ahead(luck.between(-3.1, 3.1)) * luck.between(0.1, 2.5);
                let half = Vec2::new(luck.between(0.05, 0.2), luck.between(0.08, 0.32)) * white;
                out.patch(lift(p, (s.swell)(p) + 0.04), ahead(luck.between(-3.1, 3.1)), half, 0xe8f2f2, 0);
            }
        }
    }

    /// Old green trawl over whoever is caught.
    fn nets(&self, s: &Senses, out: &mut Batch) {
        let Some((kind, at)) = self.in_need() else { return };
        let (yaw, size, wide, high) = match self.pod.netted() {
            Some(w) => (w.yaw, w.size, 0.13, 0.115),
            None => (self.reef.iter().find(|l| l.kind == Turtle).map_or(0.0, |t| t.yaw), 1.3, 0.42, 0.2),
        };
        let most = if kind == Whale && !s.under() { 160.0 } else { MURK * 0.7 };
        let Some(far) = s.eye.sees(at, size, most) else { return };
        // From some way off the meshes run into each other anyway.
        let (along, across) = if far > size * 7.0 { (3, 4) } else { (6, 7) };
        let z = ahead(yaw);
        let x = Vec2::new(z.y, -z.x);
        let point = |i: f32, k: f32| {
            // Over the back from one side to the other, along the trunk.
            let way = (k - 0.5) * 3.6;
            let flap = 1.0 + 0.12 * (i * 5.0 + k * 9.0).sin();
            lift(flat(at) + z * (0.36 - i * 0.62) * size + x * way.sin() * wide * size * flap, at.y + way.cos() * high * size * flap)
        };
        let mut b = crate::body::Build::default();
        let thick = 0.011 * size.min(4.0);
        for i in 0..=along {
            for k in 0..across {
                let (i0, k0, k1) = (i as f32 / along as f32, k as f32 / across as f32, (k + 1) as f32 / across as f32);
                b.bar(point(i0, k0), point(i0, k1), (thick, thick), 0x3f7a4a);
                if i < along {
                    b.bar(point(i0, k0), point(i0 + 1.0 / along as f32, k0), (thick, thick), 0x35683f);
                }
            }
        }
        // An orange float that shows where it is, on a line up to the surface.
        let top = (s.swell)(flat(at));
        let float = lift(flat(at) + x * 2.0, top);
        b.bar(point(0.5, 0.5), float, (0.02, 0.02), 0xc8b890);
        b.bar(float - Vec3::Y * 0.12, float + Vec3::Y * 0.34, (0.24, 0.16), 0xf07820);
        out.faces(&b.faces);
    }
}

/// Whoever is a little way under the surface darkens it: half sizes of the shadow, for a body of that length so far down.
fn shade(kind: Kind, size: f32, down: f32, far: f32) -> Option<Vec2> {
    let most = if kind == Whale { 12.0 } else { SHADED };
    let small = size < 0.22 || matches!(kind, Crab | Lobster | Starfish | Seahorse | Moray | Octopus | Flounder | Eel);
    if small || !(0.25..most).contains(&down) || far > (size * 90.0).min(260.0) {
        return None;
    }
    // Fainter with the depth: the dots stay as dark, but there are fewer.
    let share = 1.0 - 0.45 * smooth(0.5, most, down);
    let wide = match kind {
        Ray => 0.42,
        Turtle | Jelly => 0.32,
        Manatee | Whale => 0.17,
        _ => 0.13,
    };
    Some(Vec2::new(wide, 0.5) * size * share * 1.15)
}
