//! What the plugin sees of the game, and everything it asks of others.

use super::US;
use crate::{
    director::Now,
    drive::Pose,
    forward, left,
    set::Brick,
    show::{Hero, Ride},
    wants::{Block, Blocks, EncounterNews, Looks, Reported},
    ways::Ways,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// Our boats lie in the bay, and this is how high its water stands.
const SEA: f32 = -2.0;
/// Farther than this nobody makes out a person, or minds a car that was not there before.
const SIGHT: f32 = 150.0;

pub(super) fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
pub(super) fn is_gun(weapon: &str) -> bool {
    !matches!(weapon, "" | "bat" | "knife")
}

type Folk = (Entity, &'static Body, Option<&'static Person>, Option<&'static Seated>, Has<Dead>, Option<&'static Owner>);

#[derive(SystemParam)]
pub(super) struct Stage<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub town: Res<'w, Town>,
    pub clock: Res<'w, Clock>,
    weather: Option<Res<'w, Weather>>,
    view: Res<'w, View>,
    pub turf: Option<Res<'w, Turf>>,
    pressed: Res<'w, Pressed>,
    held: Res<'w, Held>,
    goal: Option<Res<'w, Goal>>,
    wanted: Option<Res<'w, Wanted>>,
    wallet: Option<Res<'w, Wallet>>,
    pub bodies: Query<'w, 's, Folk, Or<(With<Person>, With<Vehicle>)>>,
    pub limbs: Query<'w, 's, (&'static mut Walk, &'static mut Act), (With<Person>, Without<Player>)>,
    pub wheels: Query<'w, 's, (&'static mut Vehicle, &'static mut Pedals)>,
    crafts: Query<'w, 's, (), With<OffRoad>>,
    player: Query<'w, 's, Entity, With<Player>>,
    pub blips: ResMut<'w, Blips>,
    make_person: MessageWriter<'w, MakePerson>,
    make_car: MessageWriter<'w, MakeCar>,
    pub release: MessageWriter<'w, Release>,
    pub get_in: MessageWriter<'w, GetIn>,
    pub get_out: MessageWriter<'w, GetOut>,
    pub arm: MessageWriter<'w, GiveWeapon>,
    pub attack: MessageWriter<'w, Attack>,
    pub crime: MessageWriter<'w, Crime>,
    pay: MessageWriter<'w, Pay>,
    notice: MessageWriter<'w, Notice>,
    pub say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    blocks: MessageWriter<'w, Blocks>,
    pub report: MessageWriter<'w, Reported>,
    pub news: MessageWriter<'w, EncounterNews>,
}

/// Where the player is, and what they are in.
#[derive(Clone, Copy)]
pub(super) struct Me {
    pub id: Entity,
    pub hero: Hero,
    pub car: Option<Entity>,
    /// How high the feet stand.
    pub height: f32,
    pub dead: bool,
}

impl Stage<'_, '_> {
    pub fn now(&self) -> f64 {
        self.clock.seconds
    }
    pub fn dt(&self) -> f32 {
        self.clock.dt
    }
    pub fn ground(&self, p: Vec2) -> Vec3 {
        Vec3::new(p.x, self.town.solids.ground(p, 1.2, 0.0), p.y)
    }

    pub fn me(&self) -> Option<Me> {
        let id = self.player.single().ok()?;
        let (_, body, _, seated, dead, _) = self.bodies.get(id).ok()?;
        let car = seated.map(|s| s.car);
        let ride = seated.and_then(|s| {
            let (vehicle, _) = self.wheels.get(s.car).ok()?;
            Some(Ride {
                wheels: !self.crafts.contains(s.car),
                drives: s.seat == 0,
                free: (1..4).find(|i| vehicle.seats[*i as usize].is_none()),
                ours: None,
            })
        });
        let moves = car.and_then(|c| self.bodies.get(c).ok()).map_or(body, |c| c.1);
        let hero = Hero {
            at: flat(moves.at),
            yaw: moves.yaw,
            speed: flat(moves.velocity).length(),
            ride,
            cash: self.wallet.as_ref().map_or(0, |w| w.cash),
            aims: None,
            armed: !self.held.weapon.is_empty(),
            stars: self.stars(),
            ..Hero::default()
        };
        Some(Me { id, hero, car, height: body.at.y, dead })
    }
    pub fn stars(&self) -> u8 {
        self.wanted.as_ref().map_or(0, |w| w.stars)
    }
    /// A mission, a job or a race shows its goal.
    pub fn mission(&self) -> bool {
        self.goal.as_ref().is_some_and(|g| !g.text.is_empty())
    }
    /// How things stand, for the director.
    pub fn around(&self, me: &Me, ways: &Ways) -> Now {
        let floor = self.town.solids.ground(me.hero.at, me.height + 0.5, 0.0);
        let street = me.height > -0.4 && me.height < 1.6 && me.height - floor < 1.0;
        Now {
            hour: self.clock.hour,
            rain: self.weather.as_ref().map_or(0.0, |w| w.rain),
            district: ways.district(me.hero.at),
            by_car: me.hero.drives(),
            free: !me.dead && street && self.pressed.focus == Focus::Game && me.hero.ride.is_none_or(|r| r.wheels),
            mission: self.mission(),
            stars: self.stars(),
            broke: false,
        }
    }
    /// Whom of these the player holds a gun on.
    pub fn aims(&self, at: impl Iterator<Item = (usize, Vec2)>) -> Option<usize> {
        if !self.held.threatens() || !is_gun(&self.held.weapon) {
            return None;
        }
        let line = self.view.forward.normalize_or_zero();
        let near = |p: Vec2| {
            let to = self.ground(p) + Vec3::Y * 1.1 - self.view.eye;
            let along = to.dot(line);
            ((1.0..28.0).contains(&along) && (to - line * along).length() < 0.75 && !self.blocked(self.view.eye + to)).then_some(along)
        };
        at.filter_map(|(i, p)| Some((i, near(p)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0)
    }

    // ---- what can be seen, and what is free ----

    /// Something solid between the camera and this place.
    fn blocked(&self, to: Vec3) -> bool {
        let way = to - self.view.eye;
        let off = way.length().max(0.01);
        self.town.solids.sweep(self.view.eye, way / off, off, 0.05) < off - 0.7
    }
    /// The player cannot see anything there that is up to `high` metres tall.
    pub fn hidden(&self, p: Vec2, high: f32) -> bool {
        let to = p - flat(self.view.eye);
        let off = to.length();
        if off > SIGHT {
            return true;
        }
        // Well behind the camera, and too far to be there after one turn of the head and a step.
        if off > 24.0 && to.dot(flat(self.view.forward).normalize_or_zero()) < off * -0.1 {
            return true;
        }
        let foot = self.ground(p);
        let floor = if foot.y < SEA { foot.with_y(SEA) } else { foot };
        [0.25, high * 0.55, high].into_iter().all(|h| self.blocked(floor + Vec3::Y * h))
    }
    /// The same for a car: both ends and the middle.
    pub fn car_hidden(&self, at: Vec2, yaw: f32, half: f32) -> bool {
        [0.0, 1.0, -1.0].into_iter().all(|k| self.hidden(at + forward(yaw) * half * k, 1.5))
    }
    /// Somebody can stand here, and nobody does.
    pub fn stands(&self, p: Vec2) -> bool {
        let y = self.ground(p).y;
        let (to, _) = self.town.solids.slide(p, 0.36, y + 0.35, y + 1.8);
        to.distance(p) < 0.05 && y > -0.3 && y < 1.0 && !self.bodies.iter().any(|b| flat(b.1.at).distance(p) < b.1.half.x + 0.8)
    }
    /// A car fits here. Those that pass in the next lane do not matter: in a full street there is always one of them.
    pub fn parks(&self, p: Vec2, yaw: f32, half: f32) -> bool {
        let y = self.ground(p).y;
        let clear = self.town.solids.rect_contact(p, forward(yaw), Vec2::new(1.05, half + 0.3), y + 0.3, y + 1.6).is_none();
        let way = forward(yaw);
        let beside = left(way);
        clear
            && !self.bodies.iter().filter(|b| b.2.is_none()).any(|(_, other, ..)| {
                let off = flat(other.at) - p;
                let long = forward(other.yaw);
                let reach = |axis: Vec2| long.dot(axis).abs() * other.half.z + left(long).dot(axis).abs() * other.half.x;
                off.dot(way).abs() < half + 0.8 + reach(way) && off.dot(beside).abs() < 1.35 + reach(beside)
            })
    }
    /// A box fits here, and nobody stands in it.
    pub fn builds(&self, b: &Brick) -> bool {
        let y = self.ground(b.at).y;
        let half = Vec2::new(b.size[0], b.size[2]) / 2.0;
        let clear = self.town.solids.rect_contact(b.at, forward(b.yaw), half, y + 0.2, y + 2.4).is_none();
        clear && !self.bodies.iter().any(|o| flat(o.1.at).distance(b.at) < half.length() + 0.5)
    }
    pub fn wheels_near(&self, p: Vec2, metres: f32) -> bool {
        self.bodies.iter().any(|b| b.2.is_none() && flat(b.1.at).distance(p) < metres)
    }
    /// Something else on the map wants the player there.
    pub fn marked(&self, p: Vec2, metres: f32) -> bool {
        self.blips.0.iter().any(|(key, b)| !key.starts_with(US) && b.icon != BlipIcon::Car && flat(b.at).distance(p) < metres)
    }
    /// Nothing solid between two people.
    pub fn clear(&self, from: Vec2, to: Vec2) -> bool {
        let (a, b) = (self.ground(from) + Vec3::Y * 1.1, self.ground(to) + Vec3::Y * 1.1);
        let off = a.distance(b);
        off < 0.5 || self.town.solids.sweep(a, (b - a) / off, off, 0.25) > off - 0.5
    }
    /// Free metres in front of a car: other cars, and people on their feet.
    pub fn gap(&self, me: Entity, pose: Pose) -> f32 {
        let way = forward(pose.yaw);
        let mine = self.bodies.get(me).map_or(2.2, |b| b.1.half.z);
        let mut best = 99.0f32;
        for (e, body, person, seated, dead, _) in &self.bodies {
            if e == me || seated.is_some() || (dead && person.is_some()) {
                continue;
            }
            let to = flat(body.at) - pose.at;
            let along = to.dot(way);
            let reach = if person.is_some() { 0.4 } else { body.half.z.min(1.8) };
            if (0.0..45.0).contains(&along) && (to - way * along).length() < 1.1 + body.half.x {
                best = best.min(along - mine - reach);
            }
        }
        best
    }

    // ---- what we ask for ----

    pub fn person(&mut self, seed: u32, crook: bool, looks: Option<Looks>, at: Vec2, yaw: f32) -> Entity {
        let mut entity = self.commands.spawn_empty();
        if let Some(looks) = looks {
            entity.insert(looks);
        }
        let entity = entity.id();
        let role = if crook { Role::Criminal } else { Role::Civilian };
        self.make_person.write(MakePerson { entity, owner: US, role, seed, at: self.ground(at), yaw });
        entity
    }
    pub fn car(&mut self, model: &str, paint: u32, lent: bool, afloat: bool, at: Vec2, yaw: f32) -> Entity {
        let entity = self.commands.spawn_empty().id();
        let keeper = if lent { Keeper::Story } else { Keeper::Civilian };
        let mut at = self.ground(at);
        if afloat {
            at.y = SEA;
        }
        self.make_car.write(MakeCar { entity, owner: US, model: model.into(), paint, keeper, at, yaw, motion: Motion::Free });
        entity
    }
    pub fn bricks(&mut self, key: &'static str, bricks: &[Brick]) {
        let block = |b: &Brick| {
            let size = Vec3::from_array(b.size);
            Block { centre: self.ground(b.at) + Vec3::Y * (b.up + size.y / 2.0), size, yaw: b.yaw, colour: b.colour, solid: b.solid }
        };
        let blocks = bricks.iter().map(block).collect();
        self.blocks.write(Blocks { key, blocks });
    }
    pub fn play(&mut self, name: &str, at: Option<Vec2>) {
        let at = at.map(|p| self.ground(p) + Vec3::Y);
        self.sound.write(PlaySound { name: name.into(), at, volume: 1.0, pitch: 1.0 });
    }
    pub fn give(&mut self, amount: i64, why: &str) {
        self.pay.write(Pay { amount, why: why.into() });
        if amount > 0 {
            self.play("cash", None);
        }
    }
    pub fn tell(&mut self, text: String) {
        self.notice.write(Notice { text, big: false, answer: false });
    }
}
