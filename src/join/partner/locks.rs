//! A friend who is good with locks: told to, they walk up to a locked car or to a shop that is shut, and open it while the player
//! keeps an eye on the street. They leave it alone as soon as an officer looks their way.
//!
//! Cost: a look at the cars and doors near the player while the menu is open; one line of sight twice a second while they work.

use super::*;
use crate::join::{
    closed::{Closed, Goals, shops_in},
    doors::Doors,
    tools::{self, Uses},
};
use oc_economy::plugin::Parked;
use oc_figures::wants as figures;
use oc_theft::wants::{Gear, Guarded};

/// What the player can point to, from where they stand.
const POINTS: f32 = 18.0;
/// They give it up when the player is that far away.
const ALONE: f32 = 40.0;
/// Seconds they look for a way there.
const TO_LOCK: f64 = 20.0;
/// An officer sees from here what they are doing.
const SPOTTED: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Lock {
    Car(Entity),
    /// The front door of this room.
    Shop(usize),
}
/// The lock they are to open.
pub(super) struct Job {
    lock: Lock,
    since: f64,
    /// Seconds they have worked at it.
    done: f32,
    looked: f64,
}
impl Job {
    pub fn new(lock: Lock, since: f64) -> Job {
        Job { lock, since, done: 0.0, looked: 0.0 }
    }
    pub fn begun(&self) -> bool {
        self.done > 0.0
    }
}

/// Seconds for a lock of this grade, for a friend who is this close to the player. The door of a shop is grade 3.
fn takes(grade: u8, points: i32) -> f32 {
    (3.5 + 2.5 * f32::from(grade)) * (1.0 - 0.003 * points.clamp(0, 100) as f32)
}
/// What the player means when they say "that one": near, and before them rather than behind.
fn meant(me: &Body, at: Vec2) -> f32 {
    let to = at - flat(me.at);
    to.length() * (1.5 - 0.5 * to.normalize_or_zero().dot(oc_police::ahead(me.yaw)))
}

#[derive(SystemParam)]
pub(super) struct Locks<'w, 's> {
    cars: Query<'w, 's, (Entity, &'static Body, &'static Vehicle, &'static Guarded)>,
    doors: Res<'w, Doors>,
    rooms: Res<'w, Rooms>,
    closed: Res<'w, Closed>,
    goals: Goals<'w>,
}
impl Locks<'_, '_> {
    /// The lock the player means, and what it belongs to.
    pub fn near(&self, me: &Body, hour: f32) -> Option<(Lock, String)> {
        let level = |y: f32| (y - me.at.y).abs() < 1.5;
        let cars = self.cars.iter().filter(|(_, b, v, g)| {
            g.0.locked
                && !g.0.held()
                && v.shape > 0.0
                && level(b.at.y)
                && b.at.distance(me.at) < POINTS
                && v.seats.iter().all(Option::is_none)
        });
        let cars = cars.map(|(e, b, v, _)| (meant(me, flat(b.at)), Lock::Car(e), facts::of(&v.model).name.to_string()));
        let goals = self.goals.all();
        let doors = self.doors.all().filter(|d| {
            level(d.low) && d.middle.distance(flat(me.at)) < POINTS && self.closed.locked(d.room, &self.rooms.0[d.room], hour, &goals)
        });
        let doors = doors.map(|d| {
            let shop = shops_in(&self.rooms.0[d.room]).next();
            (meant(me, d.middle), Lock::Shop(d.room), shop.map_or_else(String::new, |s| s.name.to_string()))
        });
        cars.chain(doors).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, lock, name)| (lock, name))
    }
}

type Hands<'w, 's> = Query<'w, 's, (&'static Body, &'static mut Act, &'static mut Walk, Has<Seated>, Has<Dead>), Without<Player>>;
type Metal<'w, 's> = Query<'w, 's, (&'static Body, &'static mut Guarded, Option<&'static mut Parked>)>;

/// To the lock, down to it, and open.
pub(super) fn opens(
    mut commands: Commands,
    mut p: ResMut<Partner>,
    (town, clock, doors, mut closed): (Res<Town>, Res<Clock>, Res<Doors>, ResMut<Closed>),
    player: Query<(Entity, &Body, Has<Seated>, Has<Dead>), With<Player>>,
    mut folk: Hands,
    officers: Query<(&Body, &Person), (Without<Player>, Without<Dead>)>,
    cars: Cars,
    mut guards: Metal,
    users: Query<Entity, With<Uses>>,
    (mut talk, mut sound, mut crime): (MessageWriter<Say>, MessageWriter<PlaySound>, MessageWriter<Crime>),
) {
    let mut at_it = None;
    if let Ok((me, my, rides, dead)) = player.single() {
        at_it =
            works(&mut p, &town, &clock, &doors, &mut closed, (me, my, rides || dead), &mut folk, &officers, &cars, &mut guards, |out| {
                match out {
                    Out::Say(friend, text) => say(&mut talk, friend, text),
                    Out::Click(at) => _ = sound.write(PlaySound { name: "click".into(), at: Some(at), volume: 0.8, pitch: 1.1 }),
                    Out::Crime(at) => _ = crime.write(Crime { kind: CrimeKind::Burglary, by: me, victim: None, at }),
                }
            });
    }
    if let Some(who) = at_it {
        let stir = (clock.seconds as f32 * 9.0).sin() * 0.012;
        commands.entity(who).try_insert((tools::grip(Gear::Pick, stir), Uses(Gear::Pick)));
    }
    for who in users.iter().filter(|u| Some(*u) != at_it) {
        commands.entity(who).try_remove::<(Uses, figures::Holds)>();
    }
}

enum Out {
    Say(usize, &'static str),
    Click(Vec3),
    Crime(Vec3),
}

/// Who has their hands at a lock now.
#[allow(clippy::too_many_arguments)]
fn works(
    p: &mut Partner,
    town: &Town,
    clock: &Clock,
    doors: &Doors,
    closed: &mut ResMut<Closed>,
    (_, my, busy): (Entity, &Body, bool),
    folk: &mut Hands,
    officers: &Query<(&Body, &Person), (Without<Player>, Without<Dead>)>,
    cars: &Cars,
    guards: &mut Metal,
    mut out: impl FnMut(Out),
) -> Option<Entity> {
    let now = clock.seconds;
    let points = p.now.as_ref().map_or(0, |n| p.bonds[n.friend].points);
    let n = p.now.as_mut()?;
    let job = n.job.as_mut()?;
    let (body, mut act, mut walk, seated, gone) = folk.get_mut(n.who).ok()?;
    let at = flat(body.at);
    // Where they stand for it, which way they look there, and how long it takes.
    let place = match job.lock {
        Lock::Car(car) => guards.get(car).ok().filter(|c| c.1.0.locked && c.0.velocity.length() < 0.5).and_then(|(b, g, _)| {
            let near = plans(cars, body.at);
            let door = |side: f32| {
                let out = oc_police::right(b.yaw) * side;
                (flat(b.at) + out * (b.half.x + 0.5) + oc_police::ahead(b.yaw) * 0.3, -out)
            };
            let mut doors =
                [door(-1.0), door(1.0)].into_iter().filter(|d| nav::stands(&town.solids, b.at.y, d.0, &near)).collect::<Vec<_>>();
            doors.sort_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
            doors.first().map(|(q, way)| (*q, *way, takes(g.0.grade, points)))
        }),
        Lock::Shop(room) => {
            let all = doors.all().filter(|d| d.room == room && (d.low - body.at.y).abs() < 1.5);
            let door = all.min_by(|a, b| a.middle.distance(at).total_cmp(&b.middle.distance(at)));
            door.map(|d| (d.middle + Vec2::Y * d.out * 0.65, Vec2::NEG_Y * d.out, takes(3, points)))
        }
    };
    let stops =
        busy || gone || seated || n.order != Order::Follow || n.down.is_some() || n.foe.is_some() || body.at.distance(my.at) > ALONE;
    let Some((spot, way, all)) = place.filter(|_| !stops) else {
        n.job = None;
        return None;
    };
    act.set_if_neq(Act::Move);
    let face = Some(facing(at, at + way));
    if !job.begun() && spot.distance(at) > 0.3 {
        if now - job.since > TO_LOCK {
            out(Out::Say(n.friend, "I can't get to it."));
            n.job = None;
            return None;
        }
        // The last steps straight: the car itself is in the way of any other.
        let near = plans(cars, body.at);
        let to = if spot.distance(at) < 1.2 {
            (spot - at).normalize_or_zero()
        } else {
            n.walker.way(&town.solids, &near, body.at, spot, now, clock.dt, &mut 1)
        };
        let speed = (spot.distance(at) * 3.0).clamp(0.6, 2.6);
        *walk = Walk { way: to, speed: if to == Vec2::ZERO { 0.0 } else { speed }, face: None, jump: false };
        return None;
    }
    *walk = Walk { way: Vec2::ZERO, speed: 0.0, face, jump: false };
    if !job.begun() {
        out(Out::Say(n.friend, "Keep an eye out for me."));
        if matches!(job.lock, Lock::Shop(_)) {
            out(Out::Crime(body.at));
        }
    }
    job.done += clock.dt;
    if now > job.looked + 0.5 {
        job.looked = now;
        let chest = body.at + Vec3::Y * 1.2;
        let looks = |b: &Body| {
            let to = chest - (b.at + Vec3::Y * 1.6);
            to.length() < SPOTTED
                && flat(to).normalize_or_zero().dot(oc_police::ahead(b.yaw)) > 0.2
                && clear(town, b.at + Vec3::Y * 1.6, chest)
        };
        if officers.iter().any(|(b, who)| who.role == Role::Officer && looks(b)) {
            out(Out::Say(n.friend, "Police. I was only tying my shoe."));
            n.job = None;
            return None;
        }
    }
    if job.done < all {
        return Some(n.who);
    }
    out(Out::Click(body.at + Vec3::Y));
    match job.lock {
        Lock::Car(car) => {
            if let Ok((_, mut guard, parked)) = guards.get_mut(car) {
                (guard.0.locked, guard.0.alarm, guard.0.tried) = (false, false, true);
                if let Some(mut parked) = parked {
                    (parked.locked, parked.alarmed) = (false, false);
                }
            }
            out(Out::Say(n.friend, "It's open, and it won't scream."));
        }
        Lock::Shop(room) => {
            closed.pick(room);
            out(Out::Say(n.friend, "After you."));
        }
    }
    (n.job, n.walker) = (None, default());
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_better_lock_takes_longer_and_a_friend_who_knows_the_player_is_quicker() {
        assert!(takes(4, 0) > takes(1, 0) && takes(3, 100) < takes(3, 0));
        assert!(takes(0, 100) > 2.0 && takes(4, -20) < 15.0);
    }

    #[test]
    fn the_door_before_the_player_is_meant_and_not_the_nearer_one_behind() {
        let me = Body::default();
        assert!(meant(&me, Vec2::new(0.0, 6.0)) < meant(&me, Vec2::new(0.0, -4.0)));
        assert!(meant(&me, Vec2::new(0.0, 12.0)) > meant(&me, Vec2::new(0.0, -4.0)));
    }
}
