//! What is thrown and launched, once it has left the hand: it flies, bounces, goes off, burns, smokes and shines, and people run
//! from it. Nothing of this costs anything while nothing flies and nothing burns; both have a fixed most.

use super::*;
use crate::{
    fire::{self, Fires},
    throw::{self as rules, Flight, Thing},
    trace::{CHEST, Scene, Struck, flat, forward},
    wants::{Burns, Flies, GasCloud, SmokeCloud},
};
use oc_contract::{Action, Aircraft, Owner, Rocket};
use std::{collections::VecDeque, f32::consts::TAU};

/// From the press to letting go.
const WIND: f64 = 0.22;
/// Between two throws.
const AGAIN: f64 = 0.65;
/// More than this never fly or lie about; the oldest goes.
const MOST: usize = 14;
/// Seconds a flare burns, and the ball of the flare gun.
const SHINES: (f64, f64) = (26.0, 9.0);
/// Nothing lies about longer than this.
const FORGOTTEN: f64 = 40.0;
/// The burning ball lights the ground no farther below than this: about a head, or the roof of a car.
const LICKS: f32 = 2.0;
/// The harbour is this high; below it all goes out.
const WATER: f32 = -2.0;
/// Farther from the eye than this, effects are not even asked for.
const SEEN: f32 = 110.0;
/// Somebody running for their life, metres a second.
const RUNS: f32 = 4.9;

/// Something leaves a hand or a barrel. Answered here.
#[derive(Message, Clone, Copy, Debug)]
pub struct Launch {
    pub thing: Thing,
    pub at: Vec3,
    pub velocity: Vec3,
    pub by: Entity,
    /// The car it is fired from.
    pub own: Option<Entity>,
    /// What it does to whomever it meets in flight.
    pub harm: f32,
    /// Seconds until it goes off, if not its own.
    pub fuse: Option<f64>,
    /// Where it is meant to end: somebody else threw it at the player, who is shown that place.
    pub mark: Option<Vec3>,
}

#[derive(Component)]
pub struct Missile {
    thing: Thing,
    flight: Flight,
    by: Entity,
    own: Option<Entity>,
    harm: f32,
    born: f64,
    /// It does its work then.
    due: Option<f64>,
    mark: Option<Vec3>,
    /// In the player's hand until then, to be thrown again.
    carried: Option<f64>,
    /// Shot at by this one.
    shot: Option<Entity>,
    /// It is gone then.
    until: f64,
    told_at: f64,
    turn: f32,
}

/// What burns on the ground.
#[derive(Resource, Default)]
pub struct Burning {
    fires: Fires<Entity>,
    hurt_at: f64,
    told_at: f64,
}

/// One can's smoke.
#[derive(Component)]
pub struct Cloud {
    born: f64,
}

impl Missile {
    pub fn is_gas(&self) -> bool {
        self.thing == Thing::Gas
    }
    /// Where the player should not be, if this is meant for them.
    pub fn threat(&self) -> Option<Vec3> {
        let mark = self.mark?;
        Some(if self.flight.rests { self.flight.at } else { mark })
    }
    /// Lies or rolls near these feet, still live.
    fn in_reach(&self, feet: Vec3) -> bool {
        let off = self.flight.at - feet;
        self.thing.comes_back()
            && self.carried.is_none()
            && self.flight.velocity.length_squared() < SLOW * SLOW
            && flat(off).length_squared() < REACH * REACH
            && (-0.6..1.9).contains(&off.y)
    }
}

/// The hand gets hold of what is no farther away and no faster than this.
const REACH: f32 = 1.9;
const SLOW: f32 = 7.0;
/// From the ground into the air again, and what is left on the fuse then at least.
const SCOOP: f64 = 0.3;
const GRACE: f64 = 0.9;
/// A shot this near sets it off: from the barrel, and from the eye.
const NEAR_MISS: f32 = 0.3;

type Thrower<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Body, &'static mut Combatant, &'static Act, Option<&'static Seated>, Has<Dead>, Has<HandsFull>),
    With<Player>,
>;

/// Takes up a live grenade or can at the player's feet. Before anybody else hears of the key, or it would open a door as well.
pub fn grab(
    clock: Res<Clock>,
    away: Res<trip::Away>,
    mut keys: ResMut<Pressed>,
    mut flying: Query<&mut Missile>,
    mut me: Thrower,
    mut out: Out,
) {
    if flying.is_empty() || !keys.now(Action::Interact) || keys.focus != Focus::Game {
        return;
    }
    let now = clock.seconds;
    let Ok((id, body, mut f, act, seated, dead, busy)) = me.single_mut() else { return };
    if !hand_free(&f, act, now) || seated.is_some() || dead || busy || away.is_away() {
        return;
    }
    let gap = |m: &Missile| m.flight.at.distance_squared(body.at);
    let near = flying.iter_mut().filter(|m| m.in_reach(body.at)).min_by(|a, b| gap(a).total_cmp(&gap(b)));
    let Some(mut m) = near else { return };
    keys.just.retain(|a| *a != Action::Interact);
    keys.down.retain(|a| *a != Action::Interact);
    (m.by, m.own, m.mark, m.carried) = (id, None, None, Some(now + SCOOP));
    m.due = m.due.map(|t| t.max(now + SCOOP + GRACE));
    (f.threw, f.cover) = (now, None);
    out.sound("whoosh", body.at, 0.5);
}

fn hand_free(f: &Combatant, act: &Act, now: f64) -> bool {
    !f.down(now) && !f.staggered(now) && !matches!(act, Act::GetIn | Act::GetOut | Act::Cuffed | Act::HandsUp | Act::Limp)
}

/// Says that it can be done. After the rules have cleared the prompt, and over all others: there is no time to lose.
pub fn offer(
    clock: Res<Clock>,
    prompt: Option<ResMut<Prompt>>,
    flying: Query<&Missile>,
    me: Query<(&Body, &Combatant, &Act, Option<&Seated>, Has<Dead>, Has<HandsFull>), With<Player>>,
) {
    if flying.is_empty() {
        return;
    }
    let (Some(mut prompt), Ok((body, f, act, seated, dead, busy))) = (prompt, me.single()) else { return };
    if hand_free(f, act, clock.seconds) && seated.is_none() && !dead && !busy && flying.iter().any(|m| m.in_reach(body.at)) {
        prompt.offer(95, "E  THROW IT BACK");
    }
}

/// The player's shots at what flies or lies there live. A thing the size of a fist is hit by whoever aims at it, not only by whoever
/// has a ruler: the crosshair counts as well as the barrel, which is beside it.
pub fn shot_at(
    clock: Res<Clock>,
    view: Res<View>,
    mut fired: MessageReader<Fired>,
    mut flying: Query<&mut Missile>,
    me: Query<(), With<Player>>,
) {
    if flying.is_empty() {
        fired.clear();
        return;
    }
    for shot in fired.read().filter(|f| me.contains(f.by)) {
        let along = |at: Vec3, from: Vec3, dir: Vec3, far: f32| {
            let t = (at - from).dot(dir);
            (t > 0.0 && t < far).then(|| at.distance(from + dir * t))
        };
        let way = shot.to - shot.from;
        let far = way.length().max(0.01);
        let ahead = view.forward.normalize_or(Vec3::Z);
        let seen = (shot.to - view.eye).dot(ahead) + 0.5;
        for mut m in flying.iter_mut().filter(|m| m.thing.bursts() && m.carried.is_none()) {
            // Not the player's own, just out of the hand or the barrel.
            if m.by == shot.by && clock.seconds - m.born < 0.35 {
                continue;
            }
            let at = m.flight.at;
            let barrel = along(at, shot.from, way / far, far + 0.3);
            let eye = along(at, view.eye, ahead, seen);
            if barrel.is_some_and(|d| d < NEAR_MISS) || eye.is_some_and(|d| d < NEAR_MISS) {
                m.shot = Some(shot.by);
            }
        }
    }
}

/// The arm goes back, the arc shows, and the thing flies.
pub fn player(
    clock: Res<Clock>,
    keys: Res<Pressed>,
    view: Res<View>,
    town: Res<Town>,
    (away, unarmed): (Res<trip::Away>, Res<Unarmed>),
    mut aimed: ResMut<Aimed>,
    mut folk: Folk,
    mut out: Out,
) {
    let me = folk.iter().find(|p| p.player).filter(|p| p.fight.arms.thrown().is_some() || p.fight.wind.is_some()).map(|p| p.id);
    let Some(mut p) = me.and_then(|me| folk.get_mut(me).ok()) else {
        aimed.set_if_neq(Aimed(None));
        return;
    };
    let (now, dt) = (clock.seconds, clock.dt);
    let free = p.dead.is_none() && p.seated.is_none() && !p.busy && !unarmed.0 && !away.is_away();
    let acts = !matches!(*p.act, Act::GetIn | Act::GetOut | Act::Cuffed);
    let f = &mut *p.fight;
    let able = keys.focus == Focus::Game && free && acts && !f.down(now) && !f.staggered(now);
    let Some(thrown) = f.arms.thrown().filter(|_| able) else {
        f.wind = None;
        aimed.set_if_neq(Aimed(None));
        return;
    };
    let ahead = view.forward.normalize_or(forward(p.body.yaw));
    let level = flat(ahead).normalize_or(Vec2::Y);
    let aiming = keys.is(Action::Aim);
    if f.winds != Some(thrown.thing) {
        // Something else is in the hand by now: that wants a press of its own.
        f.wind = None;
    }
    if keys.now(Action::Fire) && f.wind.is_none() && now >= f.arms.ready_at && f.fighter.swing().is_none() {
        (f.wind, f.winds) = (Some(now + WIND), Some(thrown.thing));
        f.cover = None;
        out.sound("whoosh", p.body.at, 0.5);
    }
    let up = aiming || f.wind.is_some();
    f.raised = (f.raised + if up { dt / 0.22 } else { -dt / 0.25 }).clamp(0.0, 1.0);
    f.aim_at = Some(view.eye + view.forward * 30.0);
    if up {
        p.walk.face = Some(level.x.atan2(level.y));
        p.walk.speed = p.walk.speed.min(1.95);
    }

    // Out of the hand, but never through the wall somebody stands against.
    let ways = thrown.thing.ways();
    let from = hand(&town.solids, p.body.at, level, ways.radius);
    let velocity = rules::toss(ahead, ways.speed) + p.body.velocity.with_y(0.0) * 0.6;
    if f.wind.is_some_and(|t| now >= t) {
        out.launch.write(Launch { thing: thrown.thing, at: from, velocity, by: p.id, own: None, harm: 0.0, fuse: None, mark: None });
        if thrown.thing.feared() > 0.0 {
            // Whoever sees it knows what that is.
            out.crime.write(Crime { kind: CrimeKind::WeaponShown, by: p.id, victim: None, at: p.body.at });
        }
        f.arms.spend();
        (f.wind, f.threw, f.arms.ready_at) = (None, now, now + AGAIN);
        aimed.set_if_neq(Aimed(None));
        return;
    }
    let arc = (aiming && f.raised > 0.3).then(|| rules::arc(&town.solids, from, velocity, &ways));
    aimed.set_if_neq(Aimed(arc));
}

/// Where a thing leaves the hand of somebody who stands at `feet` and throws towards `level`: never on the other side of a wall.
pub fn hand(solids: &oc_city::collide::World, feet: Vec3, level: Vec2, radius: f32) -> Vec3 {
    let chest = feet + Vec3::Y * CHEST;
    let reach = Vec3::new(level.x * 0.4, 0.22, level.y * 0.4);
    let far = reach.length();
    chest + reach / far * (solids.sweep(chest, reach / far, far, radius) - 0.02).max(0.0)
}

/// Nothing that stands there is between two places.
pub fn open(solids: &oc_city::collide::World, from: Vec3, to: Vec3) -> bool {
    let (way, far) = (to - from, from.distance(to));
    far < 0.01 || solids.sweep(from, way / far, far, 0.0) >= far - 0.01
}

/// The floor near a fire, where another flame may stand.
fn floor(solids: &oc_city::collide::World, from: Vec3, to: Vec2) -> Option<Vec3> {
    let y = solids.ground(to, from.y + 0.5, 0.0);
    let at = Vec3::new(to.x, y, to.y);
    let (a, b) = (from + Vec3::Y * 0.4, at + Vec3::Y * 0.4);
    let far = a.distance(b);
    let open = far < 0.01 || solids.sweep(a, (b - a) / far, far, 0.1) >= far - 0.01;
    ((y - from.y).abs() < 0.6 && y > WATER + 0.1 && open).then_some(at)
}

/// Lets go what leaves the hands and the barrels in this frame. On its own, as [`Out`] writes the messages that are read here.
pub fn launch(mut commands: Commands, clock: Res<Clock>, mut launches: MessageReader<Launch>, flying: Query<(Entity, &Missile)>) {
    if launches.is_empty() {
        return;
    }
    let now = clock.seconds;
    // The oldest first. Several may leave in one frame, and each takes the place of another one.
    let mut there: Vec<(f64, Entity)> = flying.iter().map(|(e, m)| (m.born, e)).collect();
    there.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut there = VecDeque::from(there);
    for l in launches.read() {
        if there.len() >= MOST
            && let Some((_, old)) = there.pop_front()
        {
            commands.entity(old).try_despawn();
        }
        let missile = Missile {
            thing: l.thing,
            flight: Flight::new(l.at, l.velocity),
            by: l.by,
            own: l.own,
            harm: l.harm,
            born: now,
            due: l.thing.ways().fuse.map(|t| now + l.fuse.unwrap_or(t)),
            mark: l.mark,
            carried: None,
            shot: None,
            until: now + if l.thing == Thing::Flare { SHINES.0 } else { FORGOTTEN },
            told_at: now,
            turn: 0.0,
        };
        let new = commands.spawn((missile, Flies(l.thing), Transform::from_translation(l.at), Owner("combat"))).id();
        there.push_back((now, new));
    }
}

/// Another game was loaded: what flew, smoked and burned belongs to the old one.
pub fn forget(
    mut commands: Commands,
    mut restored: MessageReader<Restored>,
    old: Query<Entity, Or<(With<Missile>, With<Cloud>)>>,
    mut burning: ResMut<Burning>,
    mut foes: ResMut<foes::Foes>,
) {
    if restored.read().count() == 0 {
        return;
    }
    foes.start_anew();
    old.iter().for_each(|e| commands.entity(e).try_despawn());
    burning.fires.clear();
}

/// Moves everything that flies, and does what it is for.
pub fn fly(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Res<View>,
    weather: Option<Res<Weather>>,
    mut flying: Query<(Entity, &mut Missile, &mut Transform, &mut Flies)>,
    folk: Folk,
    cars: Cars,
    mut burning: ResMut<Burning>,
    mut luck: ResMut<Luck>,
    mut blasts: MessageWriter<Blast>,
    mut rockets: MessageWriter<Rocket>,
    aircraft: Option<Res<Aircraft>>,
    mut out: Out,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    if flying.is_empty() || dt <= 0.0 {
        return;
    }
    let rain = weather.map_or(0.0, |w| w.rain);
    let bodies = all_cars(&cars);
    let people = everybody(&folk, &bodies, now);
    let scene = Scene { solids: &town.solids, people: &people, cars: &bodies };
    for (e, mut m, mut place, mut flies) in &mut flying {
        let m = &mut *m;
        let ways = m.thing.ways();
        if let Some(until) = m.carried {
            let holder = folk.get(m.by).ok().filter(|p| p.dead.is_none() && !p.fight.down(now));
            let ahead = view.forward.normalize_or(Vec3::Z);
            let level = flat(ahead).normalize_or(Vec2::Y);
            m.flight = match holder {
                Some(p) if now >= until => {
                    // Out of the hand anew: the next shot past it is not to set it off right here.
                    (m.carried, m.born) = (None, now);
                    let along = p.body.velocity.with_y(0.0) * 0.6;
                    Flight::new(hand(&town.solids, p.body.at, level, ways.radius), rules::toss(ahead, ways.speed) + along)
                }
                Some(p) => Flight { at: hand(&town.solids, p.body.at, level, ways.radius), velocity: Vec3::ZERO, rests: true },
                // Hit meanwhile: it falls out of the hand.
                None => {
                    m.carried = None;
                    Flight::new(m.flight.at, Vec3::NEG_Y * 0.1)
                }
            };
        }
        // A rocket steers for the nearest helicopter ahead of it, leading it.
        if m.thing == Thing::Shell
            && !m.flight.rests
            && let Some(craft) = aircraft.as_deref()
        {
            let pairs: Vec<(Vec3, Vec3)> = craft.0.iter().map(|c| (c.at, c.velocity)).collect();
            m.flight.velocity = rules::seek(m.flight.at, m.flight.velocity, &pairs, dt);
        }
        let (was, speed) = (m.flight.at, m.flight.velocity.length());
        // Where it goes off, if it does so in this frame.
        let mut off: Option<Vec3> = None;
        if !m.flight.rests && speed > 0.01 {
            let dir = m.flight.velocity / speed;
            let own: Vec<Entity> = [m.by].into_iter().chain(m.own).collect();
            let hit = scene.shoot(&own, was, dir, speed * dt + ways.radius);
            match hit.what {
                Struck::Person(who, part) => {
                    if m.thing == Thing::Ball {
                        out.hurt.write(Hurt {
                            who,
                            by: Some(m.by),
                            amount: m.harm * part.damage().min(1.2),
                            how: Harm::Fire,
                            at: hit.at,
                            push: dir * 3.0,
                        });
                    }
                    off = Some(hit.at - dir * 0.1);
                }
                Struck::Car(car) => {
                    if m.thing == Thing::Ball {
                        out.car.write(ShotCar { car, by: Some(m.by), amount: m.harm, at: hit.at, way: dir });
                    }
                    off = Some(hit.at - dir * 0.1);
                }
                Struck::Wall | Struck::Nothing => {
                    if let Some(side) = m.flight.step(&town.solids, &ways, dt) {
                        if ways.fuse.is_none() {
                            off = Some(m.flight.at);
                        } else if speed > 2.5 {
                            out.sound("metal_light", m.flight.at, (speed / 20.0).min(0.6));
                        }
                        if side.y < 0.5 {
                            m.turn = -m.turn;
                        }
                    }
                }
            }
            if let (Some(at), true) = (off, ways.fuse.is_some()) {
                // It drops off whomever it hit, and does its work when it is due.
                off = None;
                m.flight = Flight::new(at, (m.flight.velocity * -0.12).with_y(0.5));
            }
        }
        // A rocket in the air says the stretch it flew this frame: a helicopter on that stretch is brought down.
        if m.thing == Thing::Shell && !m.flight.rests && m.flight.at != was {
            rockets.write(Rocket { by: m.by, from: was, to: m.flight.at });
        }
        // A rocket that meets a helicopter goes off where they meet, and not on past it.
        if off.is_none()
            && m.thing == Thing::Shell
            && !m.flight.rests
            && let Some(craft) = aircraft.as_deref()
        {
            let spheres: Vec<(Vec3, f32)> = craft.0.iter().flat_map(|c| c.hull.iter().copied()).collect();
            off = rules::meet(was, m.flight.at, &spheres);
        }
        let at = off.unwrap_or(m.flight.at);
        if at.y < WATER || now >= m.until {
            if at.y < WATER {
                out.effect(Fx::Splash, at.with_y(WATER), Vec3::Y, 1.0);
            }
            commands.entity(e).try_despawn();
            continue;
        }
        let near = at.distance_squared(view.eye) < SEEN * SEEN;
        if m.due.is_some_and(|t| now >= t) && m.thing != Thing::Flare {
            off = Some(at);
        }
        if let Some(by) = m.shot.take() {
            (m.by, off) = (by, Some(at));
            out.effect(Fx::Spark, at, Vec3::Y, 0.8);
        }
        let ground = |at: Vec3| at.with_y(town.solids.ground(flat(at), at.y + 0.2, 0.0));
        if let Some(at) = off {
            let gone = match m.thing {
                Thing::Grenade | Thing::Shell => {
                    blasts.write(Blast { at, by: Some(m.by), size: m.thing.blast().unwrap_or(1.0) });
                    true
                }
                Thing::Bottle => {
                    let foot = ground(at);
                    out.sound("glass_small", at, 1.0);
                    out.effect(Fx::Glass, at, Vec3::Y, 0.7);
                    out.effect(Fx::Flame, at, Vec3::Y, 1.8);
                    if foot.y > WATER + 0.1 {
                        let dice = &mut luck.0;
                        burning.fires.pour(foot, Some(m.by), now, rain, &|a, b| floor(&town.solids, a, b), &mut || dice.unit());
                        commands.spawn((Burns, Body { at: foot, ..default() }, Owner("combat")));
                    }
                    true
                }
                Thing::Smoke => {
                    out.sound("smoke", at, 0.8);
                    let foot = ground(at);
                    commands.spawn((Cloud { born: now }, SmokeCloud { size: 1.0 }, Body { at: foot, ..default() }, Owner("combat")));
                    true
                }
                Thing::Gas => {
                    out.sound("smoke", at, 1.0);
                    let foot = ground(at);
                    commands.spawn((Cloud { born: now }, GasCloud { size: 1.0 }, Body { at: foot, ..default() }, Owner("combat")));
                    true
                }
                // It goes on burning where it fell.
                Thing::Ball => {
                    let foot = ground(at);
                    // High on a wall it only falls down: the street below does not burn for that.
                    if foot.y > WATER + 0.1 && at.y - foot.y < LICKS {
                        let dice = &mut luck.0;
                        burning.fires.light(foot, Some(m.by), 0, now, rain, &mut || dice.unit());
                    }
                    m.thing = Thing::Flare;
                    flies.set_if_neq(Flies(Thing::Flare));
                    (m.flight, m.until) = (Flight::new(at, Vec3::NEG_Y * 0.5), now + SHINES.1);
                    false
                }
                Thing::Flare => false,
            };
            if gone {
                commands.entity(e).try_despawn();
                continue;
            }
        }

        // What is seen of it on the way.
        let due = |every: f64| (now / every).floor() > ((now - f64::from(dt)) / every).floor();
        if near {
            let up = Vec3::Y * 0.8;
            match m.thing {
                // What others throw leaves a line in the air, and hisses on the ground: nobody is to say they did not see it.
                Thing::Gas if due(0.07) => out.effect(Fx::Smoke, at, Vec3::Y * 0.2, 0.28),
                Thing::Grenade if m.mark.is_some() && due(0.08) => out.effect(Fx::Smoke, at, Vec3::ZERO, 0.2),
                Thing::Bottle if due(0.06) => out.effect(Fx::Flame, at, up, 0.22),
                Thing::Shell if due(0.04) => out.effect(Fx::Smoke, at, Vec3::ZERO, 0.4),
                Thing::Ball if due(0.03) => out.effect(Fx::Flame, at, up, 0.45),
                Thing::Flare if now >= m.born + 0.4 => {
                    if due(0.12) {
                        out.effect(Fx::Flame, at + Vec3::Y * 0.05, up, 0.35);
                    }
                    if due(0.5) {
                        out.effect(Fx::Spark, at + Vec3::Y * 0.1, Vec3::Y, 0.4);
                    }
                }
                _ => {}
            }
        }
        if m.mark.is_some() && m.thing.comes_back() && due(0.45) {
            out.sound(if m.thing == Thing::Gas { "smoke" } else { "fuse" }, at, 0.5);
        }
        // Those who cannot see it hear the others.
        if m.thing.feared() > 0.0 && now - m.told_at > 0.7 {
            m.told_at = now;
            out.alarm.write(Alarm { at, kind: AlarmKind::WeaponDrawn, by: Some(m.by), reach: m.thing.feared() + 5.0 });
        }
        if !m.flight.rests {
            m.turn = (m.turn + dt * 11.0) % TAU;
        }
        let turn = match m.thing {
            Thing::Shell | Thing::Ball => Quat::from_rotation_arc(Vec3::Z, m.flight.velocity.normalize_or(Vec3::Z)),
            // On the ground it lies on its side.
            _ if m.flight.rests => Quat::from_rotation_y(m.turn),
            _ => Quat::from_euler(EulerRot::YXZ, m.flight.velocity.x.atan2(m.flight.velocity.z), m.turn, 0.0),
        };
        *place = Transform::from_translation(m.flight.at).with_rotation(turn);
    }
}

/// The flames on the ground: they spread a little, hurt who stands in them, and go out.
pub fn burn(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Res<View>,
    weather: Option<Res<Weather>>,
    mut burning: ResMut<Burning>,
    folk: Folk,
    cars: Cars,
    places: Query<(Entity, &Body), (With<Burns>, Without<Person>)>,
    mut luck: ResMut<Luck>,
    mut out: Out,
) {
    if burning.fires.is_empty() && places.is_empty() {
        return;
    }
    let (now, dt) = (clock.seconds, clock.dt);
    let rain = weather.map_or(0.0, |w| w.rain);
    let b = &mut *burning;
    let dice = &mut luck.0;
    b.fires.step(now, rain, &|from, to| floor(&town.solids, from, to), &mut || dice.unit());
    for (e, body) in &places {
        if b.fires.all().iter().all(|f| f.at.distance_squared(body.at) > 16.0) {
            commands.entity(e).try_despawn();
        }
    }
    // Every flame flickers in its own time, and every fourth smokes.
    let due = |every: f64, late: f64| ((now + late) / every).floor() > ((now + late - f64::from(dt)) / every).floor();
    for (i, f) in b.fires.all().iter().enumerate() {
        if f.at.distance_squared(view.eye) > SEEN * SEEN {
            continue;
        }
        let last = ((f.until - now) as f32 / 2.0).clamp(0.35, 1.0);
        if due(0.24, i as f64 * 0.053) {
            out.effect(Fx::Flame, f.at + Vec3::Y * 0.1, Vec3::Y * 1.3, 0.95 * last);
        }
        if i % 4 == 0 && due(0.9, i as f64 * 0.11) {
            out.effect(Fx::Smoke, f.at + Vec3::Y * 1.2, Vec3::Y * 0.8, 1.0 * last);
        }
    }
    if let Some(first) = b.fires.all().first().filter(|_| now - b.told_at > 2.0) {
        b.told_at = now;
        out.alarm.write(Alarm { at: first.at, kind: AlarmKind::WeaponDrawn, by: first.by, reach: 14.0 });
    }
    if now - b.hurt_at < fire::EVERY && now >= b.hurt_at {
        return;
    }
    b.hurt_at = now;
    // A flame licks round a low thing, but not through a wall.
    let licks = |flame: Vec3, at: Vec3| open(&town.solids, flame + Vec3::Y * 0.9, at + Vec3::Y * 0.9);
    for p in folk.iter().filter(|p| p.dead.is_none() && p.seated.is_none()) {
        if let Some(f) = b.fires.under(p.body.at, 0.0).find(|f| licks(f.at, p.body.at)) {
            let amount = if p.player { fire::HURTS_PLAYER } else { fire::HURTS };
            out.hurt.write(Hurt { who: p.id, by: f.by, amount, how: Harm::Fire, at: p.body.at + Vec3::Y * 0.6, push: Vec3::ZERO });
        }
    }
    for (car, body, ..) in &cars {
        if body.velocity.length_squared() < 9.0
            && let Some(f) = b.fires.under(body.at, body.half.x).find(|f| licks(f.at, body.at))
        {
            out.car.write(ShotCar { car, by: f.by, amount: fire::HURTS_CAR, at: f.at + Vec3::Y * 0.3, way: Vec3::Y });
        }
    }
}

/// How wide a can's smoke is after `age` seconds; `None` when it is over.
fn width(age: f32) -> Option<f32> {
    const FULL: f32 = 5.5;
    const LASTS: f32 = 15.0;
    let grown = (age / 2.5).min(1.0) * ((LASTS - age) / 3.0).min(1.0);
    // In steps, so that those who watch it are not told in every frame.
    (age < LASTS).then(|| ((1.0 + (FULL - 1.0) * grown.max(0.0)) * 4.0).round() / 4.0)
}

/// The gas is as wide as smoke, but thin: one sees through it, and what is seen of it are wisps.
pub fn gas(
    mut commands: Commands,
    clock: Res<Clock>,
    view: Res<View>,
    mut clouds: Query<(Entity, &Body, &Cloud, &mut GasCloud)>,
    mut luck: ResMut<Luck>,
    mut out: Out,
) {
    let now = clock.seconds;
    for (e, body, cloud, mut shown) in &mut clouds {
        let Some(size) = width((now - cloud.born) as f32).filter(|_| now >= cloud.born) else {
            commands.entity(e).try_despawn();
            continue;
        };
        shown.set_if_neq(GasCloud { size });
        let due = (now / 0.11).floor() > ((now - f64::from(clock.dt)) / 0.11).floor();
        if due && body.at.distance_squared(view.eye) < SEEN * SEEN {
            let way = Vec2::from_angle(luck.0.unit() * TAU) * (luck.0.unit().sqrt() * size * 0.9);
            let from = body.at + Vec3::new(way.x, 0.2 + luck.0.unit() * 1.4, way.y);
            out.effect(Fx::Smoke, from, Vec3::Y * 0.25, 0.5);
        }
    }
}

pub fn smoke(
    mut commands: Commands,
    clock: Res<Clock>,
    view: Res<View>,
    mut clouds: Query<(Entity, &Body, &Cloud, &mut SmokeCloud)>,
    mut luck: ResMut<Luck>,
    mut out: Out,
) {
    let now = clock.seconds;
    for (e, body, cloud, mut shown) in &mut clouds {
        // An older game may have been loaded.
        let Some(size) = width((now - cloud.born) as f32).filter(|_| now >= cloud.born) else {
            commands.entity(e).try_despawn();
            continue;
        };
        shown.set_if_neq(SmokeCloud { size });
        let due = (now / 0.05).floor() > ((now - f64::from(clock.dt)) / 0.05).floor();
        if due && body.at.distance_squared(view.eye) < SEEN * SEEN {
            let way = Vec2::from_angle(luck.0.unit() * TAU) * (luck.0.unit().sqrt() * size * 0.8);
            let from = body.at + Vec3::new(way.x, 0.3 + luck.0.unit() * size * 0.35, way.y);
            out.effect(Fx::Smoke, from, Vec3::Y * 0.35, 0.78);
        }
    }
}

/// How somebody at `at` gets away from the danger at `from`: straight away from it, or past the wall behind them.
fn way_out(solids: &oc_city::collide::World, at: Vec3, from: Vec3, seed: u32) -> Vec2 {
    let turn = seed as f32 % 628.0 / 100.0;
    let away = (flat(at) - flat(from)).try_normalize().unwrap_or_else(|| Vec2::from_angle(turn));
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let free = |way: Vec2| solids.sweep(at + Vec3::Y * 0.8, Vec3::new(way.x, 0.0, way.y), 2.0, 0.25);
    let mut best = (0.0, away);
    for angle in [0.0, 0.8 * side, -0.8 * side, 1.5 * side, -1.5 * side] {
        let way = Vec2::from_angle(angle).rotate(away);
        let room = free(way);
        if room >= 1.9 {
            return way;
        }
        if room > best.0 {
            best = (room, way);
        }
    }
    best.1
}

/// People near a live grenade, a fire or stinging gas drop what they do and run, whoever they are and whoever tells them how to walk. The last
/// word on their steps, after the fight has had its own.
pub fn flee(
    clock: Res<Clock>,
    town: Res<Town>,
    flying: Query<&Missile>,
    burning: Res<Burning>,
    gas: Query<(&Body, &Cloud, &GasCloud), Without<Person>>,
    mut folk: Folk,
) {
    let now = clock.seconds;
    if flying.is_empty() && burning.fires.is_empty() && gas.is_empty() {
        return;
    }
    // Where, how near is too near, and since when it is there to be seen. Who hears the shout knows where it goes.
    let thrown = flying.iter().filter(|m| m.thing.feared() > 0.0).map(|m| (m.threat().unwrap_or(m.flight.at), m.thing.feared(), m.born));
    let burns = burning.fires.all().iter().map(|f| (f.at, 2.4, 0.0));
    let stings = gas.iter().map(|(b, cloud, g)| (b.at, g.size + 0.6, cloud.born));
    let dangers: Vec<(Vec3, f32, f64)> = thrown.chain(burns).chain(stings).collect();
    for mut p in folk.iter_mut().filter(|p| !p.player && p.dead.is_none() && p.seated.is_none()) {
        let at = p.body.at;
        let slow = 0.3 + f64::from(p.person.seed % 7) * 0.08;
        let feared = |d: &&(Vec3, f32, f64)| now - d.2 > slow && (d.0.y - at.y).abs() < 4.0 && flat(d.0 - at).length() < d.1;
        let nearness = |d: &(Vec3, f32, f64)| flat(d.0 - at).length() / d.1;
        let Some(danger) = dangers.iter().filter(feared).min_by(|a, b| nearness(a).total_cmp(&nearness(b))) else { continue };
        if p.fight.down(now)
            || p.fight.staggered(now)
            || matches!(*p.act, Act::Cuffed | Act::HandsUp | Act::GetIn | Act::GetOut | Act::Limp)
        {
            continue;
        }
        *p.walk = Walk { way: way_out(&town.solids, at, danger.0, p.person.seed), speed: RUNS, face: None, jump: false };
        p.act.set_if_neq(Act::Move);
        (p.fight.trigger, p.fight.act) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cloud_grows_stays_and_goes() {
        assert_eq!((width(0.0), width(6.0), width(15.0)), (Some(1.0), Some(5.5), None));
        assert!(width(14.0).unwrap() < 3.0);
    }
}
