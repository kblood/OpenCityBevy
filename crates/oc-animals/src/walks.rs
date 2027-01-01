//! People who walk a dog on a lead. The person is a real one of the game's: here is only decided where they go, and the dog keeps
//! near them, sniffs, and hides behind them. When something frightens them they go to the crowd, and the dog runs along.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, left, lift, off_line, turn, yaw_of},
    pets::{Pet, bumped},
    places::free as open,
    wants::{Din, Hero, Leg, News, Order, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_beasts::four::joint::NECK_TOP;

pub const MOST: usize = 2;
const GONE: f32 = 215.0;
/// The length of the lead.
pub const LEAD: f32 = 2.2;
const PACE: f32 = 1.15;

/// What they say when the player comes by: where to find the others.
const TALES: [&str; 6] = [
    "Keep off the lake's east bank. I saw an alligator lie there, as long as a car.",
    "If you like dolphins, stand on the quay by the pontoons. Better still, take a boat out.",
    "Somebody swam past the mole and had a shark round them. It gives you time to leave. Take it.",
    "There are pelicans on the piles by the pontoons. They drop into the water like stones.",
    "The stray dogs here are all right. Go slowly and let them see your hand.",
    "He barks at the herons. They stand along the lake and don't even look at him.",
];
const THANKS: [&str; 3] = ["He likes you.", "Careful, now you have a friend.", "Good boy. Say hello."];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Heel {
    Walks,
    Sniffs(f32),
    /// Behind the person, for so many seconds.
    Cowers(f32),
    Stunned(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Walk {
    pub id: u32,
    pub dog: Creature,
    /// Where the person was last seen, how fast they went, and whether they are on their feet; `None` before they are there.
    pub person: Option<(Vec3, Vec3, bool)>,
    pub order: Order,
    /// They belong to the crowd now.
    pub freed: bool,
    /// Another player is near enough to see the dog: the walk does not end for being far from this one.
    pub held: bool,
    lost: bool,
    heel: Heel,
    danger: Vec2,
    leg: u32,
    side: f32,
    /// Seconds: until it sniffs somewhere, stands still, without getting on, since it was made; and until they speak again.
    sniff: f32,
    halt: f32,
    stuck: f32,
    age: f32,
    quiet: f32,
    /// Until the dog barks at a noise again.
    bark: f32,
    lines: u32,
}

impl Walk {
    /// Where the lead is held and where it ends, while there is one.
    pub fn lead(&self) -> Option<(Vec3, Vec3)> {
        let (at, _, up) = self.person?;
        let near = flat(at).distance(flat(self.dog.at)) < LEAD + 0.8;
        let hand = at + Vec3::Y * 0.85 + lift(ahead(self.dog.yaw) * 0.1, 0.0);
        let collar = self.dog.breed()?.model.joints[NECK_TOP].place;
        let neck = self.dog.at + lift(ahead(self.dog.yaw) * collar.z, collar.y) * self.dog.size;
        (near && up && !matches!(self.heel, Heel::Stunned(_))).then_some((hand, neck))
    }
}

#[derive(Clone, Debug)]
pub struct Walks {
    pub list: Vec<Walk>,
    pub legs: Vec<Leg>,
    luck: Luck,
    count: u32,
    /// Seconds in which nobody comes out with a dog.
    afraid: f32,
    /// The dogs of walkers whom other players' machines keep, only drawn here.
    pub guests: Vec<Walk>,
}

/// Somebody else's walker, as this machine sees them.
#[derive(Clone, Copy, Debug)]
pub struct Led {
    pub id: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub up: bool,
    pub coat: u8,
    pub size: f32,
}

impl Walks {
    pub fn new(seed: u64, legs: Vec<Leg>) -> Walks {
        Walks { list: Vec::new(), legs, luck: Luck(seed), count: 0, afraid: 0.0, guests: Vec::new() }
    }

    /// Where the person of a walk is now: their feet, their speed, and whether they stand. `None` when there is nobody any more.
    pub fn person(&mut self, id: u32, now: Option<(Vec3, Vec3, bool)>) {
        if let Some(w) = self.list.iter_mut().find(|w| w.id == id) {
            w.lost |= now.is_none() && w.person.is_some();
            w.person = now;
        }
    }

    /// Who walks a dog by another player's machine, each step anew. A dog of somebody who is no longer here goes with them.
    pub fn follow(&mut self, led: &[Led]) {
        self.guests.retain(|w| led.iter().any(|l| l.id == w.id));
        for l in led {
            let person = Some((l.at, l.velocity, l.up));
            if let Some(w) = self.guests.iter_mut().find(|w| w.id == l.id) {
                w.person = person;
                continue;
            }
            let mut luck = Luck(u64::from(l.id));
            let mut dog = Creature::new(Kind::Dog, l.at + lift(ahead(l.yaw), 0.0), l.yaw, &mut luck);
            (dog.coat, dog.size) = (l.coat % crate::breeds::coats(Kind::Dog) as u8, l.size);
            self.guests.push(Walk {
                id: l.id,
                dog,
                person,
                order: Order::default(),
                freed: false,
                held: false,
                lost: false,
                heel: Heel::Walks,
                danger: Vec2::ZERO,
                leg: 0,
                side: 0.0,
                sniff: luck.between(6.0, 20.0),
                halt: 0.0,
                stuck: 0.0,
                age: 0.0,
                quiet: 0.0,
                bark: 0.0,
                lines: 0,
            });
        }
    }

    /// There is shooting, or a hunt: nobody comes out with a dog for so many seconds.
    pub fn stay_in(&mut self, seconds: f32) {
        self.afraid = self.afraid.max(seconds);
    }

    /// Returns the dogs whose people are gone: they become strays.
    pub fn plan(&mut self, s: &Senses, fresh: bool, told: &mut Told) -> Vec<Pet> {
        let mut strays = Vec::new();
        let luck = &mut self.luck;
        self.list.retain(|w| {
            let far = s.far(w.dog.at);
            let never = w.person.is_none() && !w.lost && w.age > 5.0;
            if w.lost {
                let mut pet = Pet::new(Kind::Dog, w.dog.at, w.dog.yaw, luck);
                pet.body = w.dog;
                strays.push(pet);
            } else if never || !w.held && (far > GONE || far > 62.0 && (fresh || s.hidden(w.dog.at, 62.0))) {
                // Whom the crowd has taken over is theirs to remove.
                if !w.freed {
                    told.add(News::DropWalker(w.id));
                }
            } else {
                return true;
            }
            false
        });
        let wanted = match s.hour {
            _ if s.rain > 0.5 => 0,
            h if (6.0..23.0).contains(&h) => MOST,
            _ => 0,
        };
        if self.list.len() >= wanted || self.legs.is_empty() || self.afraid > 0.0 {
            return strays;
        }
        let near = if fresh { 14.0 } else { 30.0 };
        let (mut found, mut count) = (None, 0);
        for (i, leg) in self.legs.iter().enumerate() {
            let at = lift((leg.a + leg.b) / 2.0, 0.0);
            let far = s.far(at);
            let alone = self.list.iter().all(|w| flat(w.dog.at).distance(flat(at)) > 25.0);
            if far < near || far > 58.0 || leg.a.distance(leg.b) < 14.0 || !alone || !(fresh || s.hidden(at, near)) {
                continue;
            }
            count += 1;
            if self.luck.below(count) == 0 {
                found = Some(i as u32);
            }
        }
        if let Some(leg) = found {
            let (a, b) = (self.legs[leg as usize].a, self.legs[leg as usize].b);
            let way = (b - a).normalize_or(Vec2::Y);
            let side = self.luck.between(-0.4, 0.4);
            let p = (a + b) / 2.0 + left(way) * side;
            let yaw = yaw_of(way);
            let at = lift(p, s.solids.ground(p, 0.6, 0.0));
            // Not into a stall or a tree, nor upon somebody. The next look finds another place.
            let room = open(s.solids, p, at.y, 0.35) && open(s.solids, p + way, at.y, 0.26);
            if !room || s.movers.iter().any(|m| m.gap(p) < 1.2) {
                return strays;
            }
            let dog = Creature::new(Kind::Dog, at + lift(way * 1.0, 0.0), yaw, &mut self.luck);
            self.count += 1;
            told.add(News::MakeWalker { id: self.count, seed: self.luck.roll(), at, yaw });
            self.list.push(Walk {
                id: self.count,
                dog,
                person: None,
                order: Order::default(),
                freed: false,
                held: false,
                lost: false,
                heel: Heel::Walks,
                danger: Vec2::ZERO,
                leg,
                side,
                sniff: self.luck.between(6.0, 20.0),
                halt: 0.0,
                stuck: 0.0,
                age: 0.0,
                quiet: 0.0,
                bark: 0.0,
                lines: self.luck.roll(),
            });
        }
        strays
    }

    pub fn hear(&mut self, at: Vec3, din: Din, told: &mut Told) {
        for w in &mut self.list {
            let far = w.dog.at.distance(at);
            if far > din.reach() || matches!(w.heel, Heel::Stunned(_)) {
                continue;
            }
            match din {
                Din::Horn | Din::Siren if w.bark > 0.0 => {}
                Din::Horn | Din::Siren => {
                    w.bark = self.luck.between(6.0, 10.0);
                    told.sound("bark", w.dog.at, 0.8, self.luck.between(0.9, 1.1) * w.dog.voice());
                    w.dog.pose = Pose::Call;
                }
                _ => {
                    (w.heel, w.danger) = (Heel::Cowers(self.luck.between(5.0, 9.0)), flat(at));
                    if far < 50.0 {
                        free(w, told);
                    }
                }
            }
        }
    }

    /// A fight, or a weapon in somebody's hand: who walks a dog there goes on by the crowd's rules, and the dog hides behind them.
    pub fn threat(&mut self, at: Vec3, reach: f32, told: &mut Told) {
        for w in &mut self.list {
            let near = w.person.is_some_and(|(p, _, _)| p.distance(at) < reach);
            if near && !matches!(w.heel, Heel::Stunned(_)) {
                (w.heel, w.danger) = (Heel::Cowers(self.luck.between(4.0, 7.0)), flat(at));
                free(w, told);
            }
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> bool {
        let mut touched = false;
        for w in &mut self.list {
            if off_line(w.dog.middle(), from, to) < w.dog.girth().0 {
                w.knock((to - from).normalize_or_zero() * 2.0, self.luck.between(12.0, 18.0), told);
                free(w, told);
                touched = true;
            }
        }
        touched
    }

    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> bool {
        let Some(w) = self.list.iter_mut().find(|w| w.dog.middle().distance(at) < reach) else { return false };
        let push = lift((flat(w.dog.at) - flat(at)).normalize_or_zero() * 2.0, 1.0);
        w.knock(push, self.luck.between(8.0, 12.0), told);
        free(w, told);
        true
    }

    fn at_hand(&self, hero: &Hero) -> Option<usize> {
        let near = |w: &Walk| w.dog.at.distance(hero.at) < 1.8 && !w.freed && matches!(w.heel, Heel::Walks | Heel::Sniffs(_));
        self.list.iter().position(near)
    }
    pub fn offer(&self, hero: &Hero) -> Option<&'static str> {
        self.at_hand(hero).map(|_| "E  STROKE THE DOG")
    }
    pub fn stroke(&mut self, hero: &Hero, told: &mut Told) {
        let Some(i) = self.at_hand(hero) else { return };
        let w = &mut self.list[i];
        (w.heel, w.halt, w.quiet) = (Heel::Sniffs(4.0), 5.0, 20.0);
        w.dog.face(yaw_of(flat(hero.at) - flat(w.dog.at)), 3.2);
        told.add(News::Speak(THANKS[self.luck.below(THANKS.len())]));
    }

    pub fn step(&mut self, s: &Senses, told: &mut Told, dt: f32) {
        self.afraid = (self.afraid - dt).max(0.0);
        for w in &mut self.guests {
            w.dog.keep();
            w.halt = (w.halt - dt).max(0.0);
            if let Some((at, velocity, up)) = w.person {
                heel(w, s, at, velocity, up, &mut self.luck, dt);
            }
        }
        for w in &mut self.list {
            w.dog.keep();
            w.age += dt;
            w.quiet -= dt;
            w.bark = (w.bark - dt).max(0.0);
            let Some((at, velocity, up)) = w.person else {
                w.dog.tread(s.solids, Vec2::ZERO, 0.0, dt);
                continue;
            };
            if !up {
                // The dog stays with somebody who lies there.
                free(w, told);
            }
            if !w.freed {
                guide(w, &self.legs, s, flat(at), velocity, &mut self.luck, told, dt);
            }
            heel(w, s, at, velocity, up, &mut self.luck, dt);
            if let Heel::Stunned(_) = w.heel {
                continue;
            }
            if let Some(push) = bumped(&mut w.dog, s.solids, s.movers) {
                w.knock(push, self.luck.between(12.0, 18.0), told);
                if !w.freed {
                    // Only for who is there to hear it.
                    if s.hero.is_some_and(|h| flat(h.at).distance(flat(at)) < 15.0) {
                        told.add(News::Speak("My dog! Look where you drive!"));
                    }
                    w.halt = 20.0;
                }
            }
        }
    }
}

fn free(w: &mut Walk, told: &mut Told) {
    if !w.freed && w.person.is_some() {
        w.freed = true;
        told.add(News::FreeWalker(w.id));
    }
}

impl Walk {
    fn knock(&mut self, push: Vec3, seconds: f32, told: &mut Told) {
        if !matches!(self.heel, Heel::Stunned(_)) {
            told.sound("yelp", self.dog.at, 0.9, self.dog.voice());
        }
        self.dog.velocity = push.clamp_length_max(7.0);
        self.heel = Heel::Stunned(seconds);
    }
}

/// Along the pavement and round the block, never over a street.
fn guide(w: &mut Walk, legs: &[Leg], s: &Senses, at: Vec2, velocity: Vec3, luck: &mut Luck, told: &mut Told, dt: f32) {
    // Somebody near who does not run is told something.
    if let Some(h) =
        s.hero.filter(|h| h.on_foot && !h.busy && w.quiet < 0.0 && flat(h.at).distance(at) < 4.0 && flat(h.velocity).length() < 2.5)
    {
        w.lines = w.lines.wrapping_add(1);
        told.add(News::Speak(TALES[w.lines as usize % TALES.len()]));
        (w.quiet, w.halt) = (45.0, 4.5);
        w.order.face = Some(yaw_of(flat(h.at) - at));
    }
    if w.halt > 0.0 {
        w.halt -= dt;
        (w.order.way, w.order.speed) = (Vec2::ZERO, 0.0);
        return;
    }
    let Some(leg) = legs.get(w.leg as usize) else { return };
    let long = leg.a.distance(leg.b);
    let way = (leg.b - leg.a).normalize_or(Vec2::Y);
    let along = (at - leg.a).dot(way);
    if along > long - 0.8 {
        // On round the corner, or back when there is none.
        let ways: Vec<u32> = leg.next.iter().copied().filter(|n| *n != w.leg ^ 1 && (*n as usize) < legs.len()).collect();
        w.leg = if ways.is_empty() { w.leg ^ 1 } else { ways[luck.below(ways.len())] };
        w.stuck = 0.0;
        return;
    }
    let goal = leg.a + way * (along.max(0.0) + 2.5).min(long) + left(way) * w.side;
    w.order = Order { way: (goal - at).normalize_or_zero(), speed: PACE, face: None };
    w.stuck = if flat(velocity).length() < 0.3 { w.stuck + dt } else { 0.0 };
    if w.stuck > 3.0 {
        // Something stands there: first round it, then back.
        w.stuck = 0.0;
        w.side = if w.side.abs() < 0.8 { if w.side > 0.0 { -0.9 } else { 0.9 } } else { 0.0 };
        if w.side == 0.0 {
            w.leg ^= 1;
        }
    }
}

fn heel(w: &mut Walk, s: &Senses, at: Vec3, velocity: Vec3, up: bool, luck: &mut Luck, dt: f32) {
    let (here, person) = (flat(w.dog.at), flat(at));
    let pace = flat(velocity).length();
    let way = if pace > 0.3 { flat(velocity) / pace } else { ahead(w.order.face.unwrap_or(w.dog.yaw)) };
    let go = |w: &mut Walk, goal: Vec2, most: f32, still: Pose| {
        let d = goal - here;
        let far = d.length();
        if far > 0.3 {
            w.dog.pose = Pose::Stand;
            w.dog.tread(s.solids, d, (pace.min(2.0) + far * 1.4).min(most), dt);
        } else {
            w.dog.tread(s.solids, Vec2::ZERO, 0.0, dt);
            w.dog.pose = still;
        }
    };
    match w.heel {
        Heel::Stunned(left) => {
            w.dog.slump(s.solids, dt);
            w.heel = if left > dt { Heel::Stunned(left - dt) } else { Heel::Cowers(6.0) };
            return;
        }
        Heel::Cowers(left) => {
            let behind = person + (person - w.danger).normalize_or(Vec2::Y) * 0.8;
            go(w, behind, 7.0, Pose::Lie);
            w.heel = if left > dt { Heel::Cowers(left - dt) } else { Heel::Walks };
        }
        Heel::Sniffs(left) => {
            w.dog.tread(s.solids, Vec2::ZERO, 0.0, dt);
            w.dog.pose = Pose::Low;
            w.heel = if left > dt { Heel::Sniffs(left - dt) } else { Heel::Walks };
        }
        Heel::Walks if !up => go(w, person + ahead(w.dog.yaw + 1.6) * 0.9, 5.0, Pose::Lie),
        Heel::Walks => {
            let side = if w.id.is_multiple_of(2) { 0.55 } else { -0.55 };
            let goal = if pace > 0.3 || w.freed { person + way * 1.2 + left(way) * side } else { here };
            go(w, goal, if w.freed { 7.2 } else { 4.0 }, if w.halt > 1.0 || pace < 0.3 { Pose::Sit } else { Pose::Stand });
            w.sniff -= dt;
            if w.sniff < 0.0 && !w.freed {
                (w.sniff, w.heel, w.halt) = (luck.between(12.0, 30.0), Heel::Sniffs(2.4), w.halt.max(2.6));
                w.dog.yaw = turn(0.0, w.dog.yaw + side * 0.8);
            }
        }
    }
    // The lead does not get longer.
    let d = flat(w.dog.at) - person;
    if !w.freed && d.length() > LEAD {
        let to = s.solids.slide(person + d.normalize_or_zero() * LEAD, 0.2, w.dog.at.y + 0.25, w.dog.at.y + 0.6).0;
        w.dog.at = lift(to, w.dog.at.y);
    }
}
