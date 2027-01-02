//! Joins the rules to the game through `oc-contract`.

mod aboard;
mod blows;
mod boot;
mod foes;
mod hurts;
mod loot;
mod orders;
mod shots;
mod throw;
mod trip;
mod wheel;

pub use throw::Launch;

use crate::{
    cover::Cover,
    driveby::Shake,
    health::Balance,
    melee::{Fighter, Turns},
    trace::{Car, Pose, Someone},
    wants::{
        AimHelp, Aimed, Blackout, Blast, Breathing, Choked, Cuffed, Fits, Fitted, HandsFull, InCover, Incoming, Kneels, OpenDoors, Scope,
        ShotCar, TurnView, Unarmed, Wields,
    },
    weapons::{Arms, Recoil, find},
};
use bevy::{
    ecs::{query::QueryData, system::SystemParam},
    prelude::*,
};
use oc_contract::*;

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ShotCar>()
            .add_message::<oc_contract::Rocket>()
            .add_message::<oc_contract::TakeWeapon>()
            .add_message::<Cuffed>()
            .add_message::<crate::wants::OpenBoot>()
            .add_message::<crate::wants::OpenCabinet>()
            .add_message::<crate::wants::ClothesFromBoot>()
            .add_message::<crate::wants::Stow>()
            .add_message::<crate::wants::Bought>()
            .init_resource::<crate::wants::BootRoom>()
            .init_resource::<boot::Trunk>()
            .init_resource::<Menu>()
            .add_message::<DivedOut>()
            .add_message::<TurnView>()
            .add_message::<Blast>()
            .add_message::<throw::Launch>()
            .add_message::<Say>()
            .add_message::<Utter>()
            .add_message::<Hint>()
            .init_resource::<Aimed>()
            .init_resource::<Scope>()
            .init_resource::<Breathing>()
            .init_resource::<Choked>()
            .init_resource::<Incoming>()
            .init_resource::<foes::Foes>()
            .init_resource::<Fits>()
            .init_resource::<wheel::Hand>()
            .init_resource::<throw::Burning>()
            .init_resource::<Held>()
            .init_resource::<AimHelp>()
            .init_resource::<Blackout>()
            .init_resource::<InCover>()
            .init_resource::<Takedown>()
            .init_resource::<Unarmed>()
            .init_resource::<crate::wants::Lenient>()
            .init_resource::<crate::wants::TeamSmoke>()
            .init_resource::<crate::wants::GasOut>()
            .init_resource::<crate::wants::OutOfReach>()
            .init_resource::<trip::Away>()
            .init_resource::<Manners>()
            .insert_resource(Luck(Dice(0x0C0B)));
        // The last word on `Walk` and `Act` before core moves the bodies: the down lie still, fighters face each other.
        let running = |keys: Res<Pressed>| keys.focus != Focus::Paused;
        app.add_systems(
            Update,
            (
                orders::equip,
                orders::others,
                foes::plan,
                orders::player,
                throw::player,
                foes::choke,
                orders::steer,
                throw::flee,
                throw::offer,
                aboard::show,
                orders::empty_hands,
            )
                .chain()
                .after(Phase::Think)
                .before(Phase::Move)
                .run_if(resource_exists::<Town>)
                .run_if(running),
        );
        app.add_systems(
            Update,
            (boot::page, wheel::turn, throw::grab)
                .chain()
                .after(Phase::Input)
                .after(RingSet::Input)
                .before(Phase::Think)
                .run_if(resource_exists::<Town>),
        );
        // The one ring (F6) is the HUD's; these are here too, so that the weapons work where the HUD is not (tests, the plays' small worlds).
        app.init_resource::<oc_contract::RingOffers>().init_resource::<oc_contract::RingOpen>().add_message::<oc_contract::Chose>();
        app.add_systems(Update, wheel::offer_weapons.in_set(RingSet::Offer).run_if(ring_open).run_if(resource_exists::<Town>));
        app.add_systems(Update, wheel::take_weapon.after(Phase::Input).before(Phase::Think).run_if(resource_exists::<Town>));
        app.add_systems(
            Update,
            (
                shots::shoot,
                blows::strike,
                throw::launch,
                throw::forget,
                throw::shot_at,
                throw::fly,
                throw::burn,
                throw::smoke,
                throw::gas,
                foes::mark,
                foes::gas_out,
            )
                .chain()
                .in_set(Phase::Contact)
                .run_if(resource_exists::<Town>),
        );
        app.add_systems(
            Update,
            (
                (loot::give, loot::paid, loot::take, boot::stow).chain(),
                hurts::accidents,
                hurts::suffer,
                trip::travel,
                loot::lay_out,
                loot::let_go,
                loot::pick_up,
                hurts::mend,
                (loot::save, boot::save).chain(),
                loot::show_hands,
            )
                .chain()
                .in_set(Phase::React)
                .run_if(resource_exists::<Town>),
        );
    }
}

/// Everything a fight needs to know about one person.
#[derive(Component, Default)]
pub struct Combatant {
    pub arms: Arms,
    fighter: Fighter,
    recoil: Recoil,
    balance: Balance,
    cover: Option<Cover>,
    /// What an [`Attack`] asked for.
    order: Option<Order>,
    /// How far the gun is up, 0 to 1, and how long a shot from the hip keeps it there.
    raised: f32,
    raise_until: f64,
    /// The trigger is pulled; true for a new press. Used up by the next shot.
    trigger: Option<bool>,
    /// A press waits this long for the gun to come up.
    press_until: f64,
    aim_at: Option<Vec3>,
    /// Fires round or over the cover without looking, from here.
    blind: Option<Vec3>,
    shots: u32,
    last_shot: f64,
    down_until: f64,
    stagger_until: f64,
    flinch_until: f64,
    /// An NPC raises its guard between these.
    guard: (f64, f64),
    dodge: Vec2,
    /// Faces this one while striking.
    foe: Option<Entity>,
    hurt_at: f64,
    /// Who hurt them, and when.
    foes: Vec<(Entity, f64)>,
    /// Whom the police heard about already for this victim, and when.
    accused: Vec<(Entity, f64)>,
    /// The cars that hit them, and when.
    cars: Vec<(Entity, f64)>,
    shown_at: f64,
    shot_told_at: f64,
    fight_told_at: f64,
    /// Fastest drop since the feet left the ground.
    fall: f32,
    /// Head height while crouched behind cover; the wall's normal and what still comes through.
    low: Option<f32>,
    shield: Option<(Vec2, f32)>,
    /// Sits in a car; the weapon that waits until there is room or a hand for it; what the road does to the aim.
    sits: bool,
    stowed: Option<&'static str>,
    /// Lost the gun in a knock-out and has it no more: until a weapon is in the hand again, an officer or a criminal does not aim or fire.
    pub disarmed: bool,
    /// What was in the hand at death, and the rounds in it.
    fell_with: Option<(&'static str, u32)>,
    shake: Shake,
    /// The arm goes back for a throw until then, and when the last one left the hand.
    wind: Option<f64>,
    /// What the player's arm goes back with.
    winds: Option<crate::throw::Thing>,
    threw: f64,
    /// The player switched the lamp on the gun off. On a gun without one it says nothing.
    lamp_off: bool,
    /// The act written here last, so that nobody else's is undone.
    act: Option<Act>,
}

#[derive(Clone, Copy)]
struct Order {
    target: Vec3,
    skill: f32,
    until: f64,
    /// A blow has answered it: the next one takes another request.
    struck: bool,
}

impl Combatant {
    /// Stays on the ground at least until then.
    pub fn sleep_until(&mut self, until: f64) {
        self.down_until = self.down_until.max(until);
    }
    fn down(&self, now: f64) -> bool {
        now < self.down_until
    }
    fn staggered(&self, now: f64) -> bool {
        now < self.stagger_until
    }
    /// Goes for somebody, or did a moment ago.
    fn fights(&self, now: f64) -> bool {
        self.order.is_some_and(|o| now < o.until + 1.5)
    }
    /// Fights, or stands there with something to strike with and only threatens yet.
    fn menaces(&self, now: f64) -> bool {
        self.fights(now) || self.arms.club().is_some()
    }
    /// Got up a moment ago: nobody strikes them down again before they can lift a hand.
    fn rises(&self, now: f64) -> bool {
        const FINDS_THEIR_FEET: f64 = 0.8;
        self.down_until > 0.0 && now < self.down_until + FINDS_THEIR_FEET
    }
    /// Fighting or hurt a moment ago, so not to be surprised.
    fn wary(&self, now: f64) -> bool {
        self.fights(now) || (self.hurt_at > 0.0 && now - self.hurt_at < 10.0)
    }
    /// True the first time in `every` seconds.
    fn once(list: &mut Vec<(Entity, f64)>, who: Entity, now: f64, every: f64) -> bool {
        list.retain(|(_, at)| now - at < every);
        let new = list.iter().all(|(e, _)| *e != who);
        if new {
            list.push((who, now));
        }
        new
    }
    /// A drawn gun among people is a crime of its own.
    fn show_gun(&mut self, id: Entity, at: Vec3, people: &[Someone<Entity>], now: f64, out: &mut Out) {
        let company = |s: &Someone<Entity>| s.id != id && s.at.xz().distance(at.xz()) < 12.0 && s.pose != Pose::Lying;
        let harmless = self.arms.thrown().is_some_and(|t| t.thing.feared() == 0.0);
        if !harmless && self.raised > 0.5 && now - self.shown_at > 8.0 && people.iter().any(company) {
            self.shown_at = now;
            out.alarm.write(Alarm { at, kind: AlarmKind::WeaponDrawn, by: Some(id), reach: 12.0 });
            out.crime.write(Crime { kind: CrimeKind::WeaponShown, by: id, victim: None, at });
        }
    }
    /// Hands free of everything that was going on.
    fn drop_everything(&mut self, until: f64) {
        self.fighter.stop(until);
        (self.trigger, self.press_until, self.raised, self.cover, self.low, self.shield, self.blind) =
            (None, 0.0, 0.0, None, None, None, None);
        self.wind = None;
        if let Some(c) = self.arms.held_mut() {
            c.rounds.stop_reload();
        }
    }
}

#[derive(QueryData)]
#[query_data(mutable)]
struct One {
    id: Entity,
    body: &'static mut Body,
    person: &'static Person,
    fight: &'static mut Combatant,
    health: &'static mut Health,
    walk: &'static mut Walk,
    act: &'static mut Act,
    motion: Option<&'static mut Motion>,
    seated: Option<&'static Seated>,
    dead: Option<&'static Dead>,
    player: Has<Player>,
    /// No hand free for a weapon.
    busy: Has<HandsFull>,
    kneels: Has<Kneels>,
}
type Folk<'w, 's> = Query<'w, 's, One>;
type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle, Option<&'static OpenDoors>), Without<Person>>;

fn all_cars(cars: &Cars) -> Vec<Car<Entity>> {
    cars.iter()
        .map(|(id, b, _, d)| Car { id, at: b.at, yaw: b.yaw, half: b.half, doors: d.map_or_else(Default::default, |d| d.0) })
        .collect()
}

/// Everybody as a bullet sees them.
fn everybody(folk: &Folk, cars: &[Car<Entity>], now: f64) -> Vec<Someone<Entity>> {
    let one = |p: OneReadOnlyItem| {
        let car = p.seated.and_then(|s| cars.iter().find(|c| c.id == s.car).map(|c| (c, s.seat)));
        let (at, yaw) = car.map_or((p.body.at, p.body.yaw), |(c, _)| (c.at, c.yaw));
        let pose = match (car, p.fight.low) {
            (Some((c, seat)), _) => Pose::Seat(c.hips(seat, p.body.at)),
            _ if p.dead.is_some() || p.fight.down(now) => Pose::Lying,
            (_, Some(head)) => Pose::Low(head),
            _ if *p.act == Act::Lie => Pose::Lying,
            _ if p.kneels => Pose::Kneeling,
            _ => Pose::Standing,
        };
        Someone { id: p.id, at, yaw, pose, car: car.map(|(c, _)| c.id) }
    };
    folk.iter().map(one).collect()
}

/// Whose turn it is to strike.
#[derive(Resource, Default)]
struct Manners(Turns<Entity>);

#[derive(Resource)]
struct Luck(Dice);

/// The messages a fight sends.
#[derive(SystemParam)]
struct Out<'w> {
    hurt: MessageWriter<'w, Hurt>,
    fired: MessageWriter<'w, Fired>,
    alarm: MessageWriter<'w, Alarm>,
    crime: MessageWriter<'w, Crime>,
    sound: MessageWriter<'w, PlaySound>,
    effect: MessageWriter<'w, Effect>,
    car: MessageWriter<'w, ShotCar>,
    turn: MessageWriter<'w, TurnView>,
    launch: MessageWriter<'w, throw::Launch>,
}
impl Out<'_> {
    fn sound(&mut self, name: &str, at: Vec3, volume: f32) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume, pitch: 1.0 });
    }
    fn effect(&mut self, kind: Fx, at: Vec3, way: Vec3, size: f32) {
        self.effect.write(Effect { kind, at, way, size });
    }
}

/// Whose deeds the police care about: officers do their work, and missions keep their own score.
fn answers_to_the_law(role: Role) -> bool {
    !matches!(role, Role::Officer | Role::Story)
}

/// The crime in hurting somebody, if it is one.
fn crime_of(by: Role, victim: Role, died: bool, how: Harm, defended: bool) -> Option<CrimeKind> {
    if !answers_to_the_law(by) || victim == Role::Story {
        return None;
    }
    Some(match (victim, died) {
        (Role::Officer, true) => CrimeKind::OfficerKilled,
        (Role::Officer, false) => CrimeKind::OfficerHurt,
        (_, true) => CrimeKind::Murder,
        (_, false) if how == Harm::Car => CrimeKind::HitAndRun,
        (_, false) if defended => return None,
        (_, false) => CrimeKind::Assault,
    })
}

/// What a new person carries.
fn first_arms(role: Role) -> Arms {
    let mut arms = Arms::default();
    let ids: &[&str] = match role {
        Role::Player => &["pistol", "bat"],
        Role::Officer => &["pistol"],
        _ => &[],
    };
    for weapon in ids.iter().filter_map(|id| find(id)) {
        arms.give(weapon, weapon.gun().map_or(0, |g| g.magazine * 3));
    }
    arms
}

#[cfg(test)]
mod tests;
