//! Pumps that were hit: smoke, fire, the blast, and who is to blame.

use super::*;
use crate::fire::{News, State};

/// Seconds between two puffs of smoke, and how far away they still show.
const PUFF: f64 = 0.12;
const SEEN: f32 = 130.0;
/// Shooting at a station is one crime every so often, not one for each shot.
const CRIME: f64 = 10.0;

pub(super) fn soot(station: usize, fires: &Fires) -> Blocks {
    let s = &STATIONS[station];
    Blocks { key: format!("fuel/{}/soot", s.id), blocks: stations::soot(s, fires.burnt(station)) }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Out<'w> {
    blast: MessageWriter<'w, Blast>,
    crime: MessageWriter<'w, Crime>,
    alarm: MessageWriter<'w, Alarm>,
    effect: MessageWriter<'w, Effect>,
    play: MessageWriter<'w, PlaySound>,
    build: MessageWriter<'w, Blocks>,
    hint: MessageWriter<'w, Hint>,
}

pub(super) fn burns(
    mut fuel: ResMut<Fuel>,
    clock: Res<Clock>,
    player: Query<(Entity, &Body), With<Player>>,
    (mut fired, mut booms, mut flames): (MessageReader<Fired>, MessageReader<Boom>, MessageReader<Flames>),
    mut out: Out,
) {
    let Ok((me, body)) = player.single() else { return };
    let (now, here) = (clock.seconds, flat(body.at));
    let Fuel { fires, puff, crime, .. } = &mut *fuel;
    let mut news = Vec::new();
    for f in fired.read() {
        if let Some(id) = stations::struck(f.to).filter(|_| f.hit.is_none()) {
            fires.shot(now, id, Some(f.by.to_bits()), &mut news);
        }
    }
    for b in booms.read() {
        fires.blast(now, b.at, b.size, b.by.map(Entity::to_bits), &mut news);
    }
    for f in flames.read() {
        fires.flames(now, f.0, None, &mut news);
    }
    fires.step(now, here, &mut news);
    for n in news {
        let who = |by: Option<u64>| by.and_then(Entity::try_from_bits);
        match n {
            News::Leak { at, by } | News::Fire { at, by } => {
                if who(by) == Some(me) && !(0.0..CRIME).contains(&(now - *crime)) {
                    *crime = now;
                    out.crime.write(Crime { kind: CrimeKind::Damage, by: me, victim: None, at });
                }
                if matches!(n, News::Leak { .. }) {
                    out.play.write(sound("metal_light", at, 0.8));
                    continue;
                }
                out.play.write(sound("fire_start", at, 1.0));
                // Whoever stands near runs.
                out.alarm.write(Alarm { at, kind: AlarmKind::Blast, by: who(by), reach: 30.0 });
                if here.distance(flat(at)) < 40.0 {
                    let text = "A burning pump blows up as a car does. Get away from it.";
                    out.hint.write(Hint { id: "pump-fire".into(), title: "Fire".into(), text: text.into() });
                }
            }
            // Over the pump: inside its box the box itself would shelter everybody.
            News::Blast { at, by } => _ = out.blast.write(Blast { at: at + Vec3::Y, by: who(by), size: 1.0 }),
            News::Soot(station) => _ = out.build.write(soot(station, fires)),
        }
    }
    if fires.pumps.is_empty() || (0.0..PUFF).contains(&(now - *puff)) {
        return;
    }
    *puff = now;
    for p in &fires.pumps {
        let at = STATIONS[p.station].box_of(p.pump);
        if here.distance(flat(at)) > SEEN {
            continue;
        }
        let mut put = |kind: Fx, up: f32, size: f32| {
            out.effect.write(Effect { kind, at: at + Vec3::Y * up, way: Vec3::Y, size });
        };
        match p.state {
            State::Leaks { .. } => put(Fx::Smoke, 0.2, 0.35),
            State::Burns { .. } => {
                put(Fx::Flame, 0.3, 1.0);
                put(Fx::Smoke, 1.0, 1.0);
            }
            State::Burnt => {}
        }
    }
}
