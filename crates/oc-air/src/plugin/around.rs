//! What happens around the aircraft: which stand where, who watches them, how the player gets at them, visitors, the police's roof,
//! and the marks on the map.

use super::*;
use crate::{
    places::{Access, PADS, POLICE_AIR, STAIRS, Whose},
    traffic::{Flight, visitor},
};

/// Farther away than this from the player aircraft come and go.
const UNSEEN: f32 = 170.0;
/// Cars use 20.
const RANK: u8 = 21;
/// Seconds to break a lock.
const LOCK: f32 = 2.6;

/// Fills empty places while nobody is near, clears away what was left behind, and lets people work at the airfield.
pub(super) fn keep_field(
    (clock, hangar): (Res<Clock>, Res<Hangar>),
    (mut field, mut blips): (ResMut<Field>, ResMut<Blips>),
    player: Query<&Body, With<Player>>,
    mut crafts: Query<(Entity, &mut Aircraft, &Vehicle, &Owner)>,
    people: Query<&Body, With<Person>>,
    mut commands: Commands,
    mut make: MessageWriter<MakePerson>,
) {
    field.wait -= clock.dt;
    let Some(me) = player.iter().next().map(|b| b.at).filter(|_| field.wait <= 0.0) else { return };
    field.wait = 1.0;
    let first = !std::mem::replace(&mut field.open, true);
    let gap = |p: Vec3| flat(p).distance(flat(me));

    let mut taken: Vec<Vec3> = Vec::new();
    let mut lent: Vec<usize> = Vec::new();
    for (entity, mut a, vehicle, owner) in &mut crafts {
        let at = a.craft.at;
        if vehicle.keeper == Keeper::Story {
            lent.push(a.kind);
        }
        if a.home.is_some_and(|k| SPOTS[k].at.distance(at) > 12.0) {
            a.home = None;
        }
        let empty = vehicle.seats.iter().all(Option::is_none);
        // A wreck that somebody else has taken over is theirs to remove.
        let left = a.home.is_none() || vehicle.shape <= 0.0;
        // What still flies comes down first; people hear and see that from afar.
        let lies = a.craft.touching || a.craft.speed() < 0.5;
        if ours(owner) && vehicle.keeper != Keeper::Story && empty && (a.craft.soaked > 25.0 || left && lies && gap(at) > UNSEEN * 1.5) {
            commands.entity(entity).try_despawn();
        } else {
            taken.push(at);
        }
    }
    for (k, spot) in SPOTS.iter().enumerate() {
        let there = field.spots[k].is_some_and(|e| crafts.get(e).is_ok_and(|a| a.1.home == Some(k)));
        let kind = IDS.iter().position(|id| *id == spot.model).unwrap_or(0);
        let room = hangar.spec(kind).reach() + 4.0;
        // What a mission has borrowed comes back to its place, and needs the room there.
        if there || lent.contains(&kind) || !first && gap(spot.at) < UNSEEN || taken.iter().any(|p| p.distance(spot.at) < room) {
            continue;
        }
        let keeper = match spot.access {
            _ if spot.police => Keeper::Police,
            Access::Free => Keeper::Nobody,
            Access::Watched | Access::Locked => Keeper::Civilian,
        };
        let mut a = Aircraft::new(kind, Craft::new(spot.at, spot.yaw));
        (a.home, a.locked) = (Some(k), spot.access == Access::Locked);
        field.spots[k] = Some(commands.spawn(a.bundle(&hangar, spot.paint, keeper)).id());
    }

    for (i, (at, yaw)) in STAFF.into_iter().enumerate() {
        let here = field.staff[i].is_some_and(|e| commands.get_entity(e).is_ok());
        if !here && gap(at) < 220.0 && (first || gap(at) > 60.0) {
            let entity = commands.spawn_empty().id();
            make.write(MakePerson { entity, owner: OWNER, role: Role::Civilian, seed: 0xa1f0 + i as u32, at, yaw });
            field.staff[i] = Some(entity);
        } else if here && gap(at) > 300.0 && field.staff[i].is_some_and(|e| people.get(e).is_ok_and(|b| gap(b.at) > 200.0)) {
            // The way out for people of one's own.
            commands.entity(field.staff[i].take().unwrap_or(Entity::PLACEHOLDER)).try_despawn();
        }
    }

    let marks =
        [("air.field", Vec3::new(-829.0, 0.0, 0.0)), ("air.dock", SPOTS[5].at), ("air.bay", PADS[0].at), ("air.meadow", SPOTS[0].at)];
    for (key, at) in marks {
        blips.0.insert(key.into(), Blip { at, icon: BlipIcon::Air, far: false });
    }
}

#[derive(SystemParam)]
pub(super) struct Ask<'w> {
    get_in: MessageWriter<'w, GetIn>,
    teleport: MessageWriter<'w, Teleport>,
    alarm: MessageWriter<'w, Alarm>,
    crime: MessageWriter<'w, Crime>,
    sound: MessageWriter<'w, PlaySound>,
}

/// Doors, locks and stairs.
pub(super) fn prompts(
    (clock, mut pressed, hangar): (Res<Clock>, ResMut<Pressed>, Res<Hangar>),
    mut field: ResMut<Field>,
    mut prompt: ResMut<Prompt>,
    me: Me,
    acts: Query<&Act>,
    mut crafts: Query<(Entity, &mut Aircraft, &Vehicle)>,
    mut ask: Ask,
) {
    let worked = std::mem::take(&mut field.pry);
    let Ok((who, body, seated, jump)) = me.single() else { return };
    if pressed.focus != Focus::Game {
        return;
    }
    if let Some(jump) = jump {
        if jump.chute.is_none() {
            prompt.offer(RANK + 2, "SPACE  OPEN THE PARACHUTE");
        }
        return;
    }
    if let Some(seated) = seated {
        if let Ok((_, a, _)) = crafts.get(seated.car) {
            // Only when something is wrong: a line over the whole flight is in the way.
            let trouble = a.craft.stalled || !a.craft.engine || a.craft.power < 0.9;
            let jumps = trouble && hangar.spec(a.kind).has_parachute();
            match a.craft.touching {
                true if a.craft.speed() < 1.0 && a.craft.rotor > 0.9 && a.craft.lever < 0.05 => prompt.offer(3, "F  GET OUT"),
                false if jumps && a.craft.at.y > crate::chute::LOWEST * 2.0 => prompt.offer(2, "F  JUMP OUT WITH THE PARACHUTE"),
                _ => {}
            }
        }
        return;
    }
    // Whoever is being arrested or lies on the ground opens no door: the same keys break them free.
    if acts.get(who).is_ok_and(|a| matches!(a, Act::HandsUp | Act::Cuffed | Act::Limp)) {
        return;
    }
    let near = |a: &Aircraft| a.craft.speed() < 2.0 && a.craft.soaked == 0.0 && at_door(&a.craft, hangar.spec(a.kind), body.at, 2.0);
    if let Some((car, mut a, vehicle)) = crafts.iter_mut().find(|c| c.2.shape > 0.0 && near(&c.1)) {
        let name = hangar.spec(a.kind).name.to_uppercase();
        // F works also where another line hides this one, but not where it stood for a car or a boat.
        let ours = |prompt: &Prompt| prompt.read_f().is_none_or(|f| f.ends_with(&name));
        // The story brings the key.
        if a.locked && vehicle.keeper != Keeper::Story {
            prompt.offer(RANK, format!("HOLD F  BREAK THE LOCK OF THE {name}"));
            if !pressed.is(Action::EnterCar) || !ours(&prompt) {
                return;
            }
            field.pry = worked + clock.dt;
            if (worked / 0.6).ceil() != (field.pry / 0.6).ceil() {
                ask.sound.write(PlaySound { name: "metal_light".into(), at: Some(body.at + Vec3::Y), volume: 0.8, pitch: 0.9 });
                ask.alarm.write(Alarm { at: body.at, kind: AlarmKind::Horn, by: Some(who), reach: 15.0 });
            }
            if field.pry < LOCK {
                return;
            }
            a.locked = false;
            ask.crime.write(Crime { kind: CrimeKind::Burglary, by: who, victim: None, at: body.at });
        } else {
            let own = matches!(vehicle.keeper, Keeper::Nobody | Keeper::Player | Keeper::Story);
            prompt.offer(RANK, format!("F  {} THE {name}", if own { "FLY" } else { "STEAL" }));
            if !pressed.now(Action::EnterCar) || !ours(&prompt) {
                return;
            }
            pressed.just.retain(|a| *a != Action::EnterCar);
        }
        ask.get_in.write(GetIn { who, car, seat: 0, force: true });
        return;
    }
    for s in &STAIRS {
        let ends = [(s.foot, s.head, s.head_yaw, "E  UP TO THE HELIPAD"), (s.head, s.foot, s.foot_yaw, "E  DOWN TO THE STREET")];
        if let Some((_, at, yaw, text)) = ends.into_iter().find(|e| e.0.distance(body.at) < 1.6) {
            prompt.offer(12, text);
            if pressed.takes(Action::Interact, &prompt, text) {
                ask.teleport.write(Teleport { who, at, yaw });
                ask.sound.write(PlaySound { name: "door".into(), at: Some(at), volume: 0.7, pitch: 0.9 });
            }
        }
    }
}

/// Shows the keys the first time the player flies each kind.
pub(super) fn welcome(
    mut got_in: MessageReader<GotIn>,
    hangar: Res<Hangar>,
    crafts: Query<&Aircraft>,
    player: Query<(), With<Player>>,
    mut field: ResMut<Field>,
    mut notice: MessageWriter<Notice>,
) {
    for g in got_in.read().filter(|g| g.seat == 0 && player.contains(g.who)) {
        let Ok(a) = crafts.get(g.car) else { continue };
        let kind = hangar.spec(a.kind).kind;
        if std::mem::replace(&mut field.shown[kind as usize], true) {
            continue;
        }
        let text = match kind {
            Kind::Heli => "{fly-up} UP · {fly-down} DOWN · {move} LEAN · {fly-left} {fly-right} TURN",
            Kind::Plane => "{forward} SPEED UP, THEN {back} LIFTS OFF · {fly-up} AND {fly-down} ARE THE THROTTLE · {enter} JUMPS OUT",
            Kind::Seaplane => "{forward} SPEED UP ON THE WATER, THEN {back} LIFTS OFF · {fly-down} LESS THROTTLE",
        };
        notice.write(Notice { text: text.into(), big: false, answer: false });
    }
}

/// Who hangs about at the police's pad gets their attention.
pub(super) fn police_air(
    clock: Res<Clock>,
    me: Me,
    wanted: Option<Res<Wanted>>,
    mut field: ResMut<Field>,
    mut notice: MessageWriter<Notice>,
    mut crime: MessageWriter<Crime>,
) {
    let Ok((who, body, ..)) = me.single() else { return };
    let near = PADS.iter().filter(|p| p.whose == Whose::Police).any(|p| {
        let up = body.at.y - p.at.y;
        flat(p.at).distance(flat(body.at)) < POLICE_AIR.x && (-1.0..POLICE_AIR.y).contains(&up)
    });
    if !near {
        field.intrudes = 0.0;
        return;
    }
    let before = field.intrudes;
    field.intrudes += clock.dt;
    if before == 0.0 {
        notice.write(Notice { text: "POLICE HELIPAD · KEEP AWAY".into(), big: false, answer: false });
    }
    // Once after four seconds, then every twenty.
    let calm = wanted.is_none_or(|w| w.stars == 0);
    if calm && ((before + 16.0) / 20.0).floor() != ((field.intrudes + 16.0) / 20.0).floor() {
        crime.write(Crime { kind: CrimeKind::Burglary, by: who, victim: None, at: body.at });
    }
}

/// Somebody else in the air. It has a `Body`, but is no `Vehicle` before the player can get at it.
#[derive(Component, Clone, Debug)]
pub struct Visitor {
    pub kind: usize,
    pub paint: u32,
    pub flight: Flight,
    pub moving: Moving,
}
impl Visitor {
    /// The pilot has left during a long stop, or given up and handed the aircraft over.
    pub fn has_pilot(&self) -> bool {
        !self.flight.rests() && !self.flight.gave_up() && !self.flight.done()
    }

    pub(super) fn aircraft(&self) -> Aircraft {
        Aircraft { moving: self.moving, ..Aircraft::new(self.kind, self.flight.craft()) }
    }
}

/// Whether somebody on foot or a car is in this hull.
fn hits(c: &Craft, spec: &Spec, body: &Body) -> bool {
    let radius = body.half.x.max(0.35);
    let long = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()) * (body.half.z - radius).max(0.0);
    let middle = body.at + Vec3::Y * body.half.y;
    body.at.distance(c.at) < spec.reach() + body.half.z + 2.0
        && [-1.0, 0.0, 1.0].iter().any(|k| touch(c, spec, middle + long * *k, radius).is_some())
}

pub(super) fn visit(
    (clock, hangar): (Res<Clock>, Res<Hangar>),
    mut field: ResMut<Field>,
    mut visitors: Query<(Entity, &mut Visitor, &mut Body), (Without<Player>, Without<Person>, Without<Vehicle>)>,
    me: Query<&Body, With<Player>>,
    others: Others,
    mut commands: Commands,
) {
    for (entity, mut v, mut body) in &mut visitors {
        let v = &mut *v;
        let spec = hangar.spec(v.kind);
        let taken = |(at, round): (Vec3, f32)| {
            let near = |b: &Body| flat(b.at).distance(flat(at)) < round + b.half.x.max(b.half.z) && (b.at.y - at.y).abs() < 3.0;
            others.iter().any(|o| near(o.1))
        };
        if v.flight.needs(spec).is_some_and(taken) {
            v.flight.hold(clock.dt);
        } else {
            let steps = (clock.dt * 40.0).ceil().max(1.0);
            for _ in 0..steps as usize {
                v.flight.step(clock.dt / steps);
            }
        }
        let craft = v.flight.craft();
        v.moving.follow(&craft, clock.dt);
        (body.at, body.yaw, body.velocity) = (craft.at, craft.yaw(), craft.velocity);
        if v.flight.done() {
            commands.entity(entity).try_despawn();
        } else if craft.at.y < 4.0 && craft.speed() > 2.5 && others.iter().any(|o| hits(&craft, spec, o.1)) {
            // Too fast to stop. It is a real aircraft from now on, and `hit_others` does the rest.
            commands.entity(entity).try_remove::<Visitor>().try_insert(v.aircraft().bundle(&hangar, v.paint, Keeper::Civilian));
        } else if v.flight.gave_up() || v.flight.rests() && me.iter().any(|b| b.at.distance(craft.at) < 25.0) {
            // The pilot is away for a coffee, and the door is open.
            let mut a = v.aircraft();
            a.craft = Craft { rotor: craft.rotor, ..Craft::new(craft.at, craft.yaw()) };
            commands.entity(entity).try_remove::<Visitor>().try_insert(a.bundle(&hangar, v.paint, Keeper::Civilian));
        }
    }
    field.visitor -= clock.dt;
    if field.visitor <= 0.0 && visitors.is_empty() {
        field.visitor = field.dice.between(60.0, 150.0);
        let (model, paint, way) = visitor(field.dice.roll() >> 4);
        let Some(kind) = IDS.iter().position(|id| *id == model) else { return };
        let spec = hangar.spec(kind);
        let flight = Flight::new(spec, way);
        let body = Body { at: flight.at, yaw: flight.yaw, velocity: flight.velocity(), half: half(spec) };
        commands.spawn((Visitor { kind, paint, flight, moving: Moving::default() }, body, Owner(OWNER)));
    }
}
