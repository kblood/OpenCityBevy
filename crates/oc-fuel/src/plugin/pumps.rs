//! At the pumps, and with a can beside a car.

use super::*;
use crate::serve::*;

const RANK: u8 = 6;
/// The hose reaches so far from a pump to the side of a car, and a little farther once it is in it.
const HOSE: f32 = 3.0;
/// So near one stands at a pump, or at a car to pour.
const BESIDE: f32 = 2.0;
/// A car stands at the station while it is this near to a pump.
const LOT: f32 = 6.0;
/// Whoever walks farther than this from the pump has hung the hose up.
const LEAVES: f32 = 6.5;

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Tell<'w> {
    pay: MessageWriter<'w, Pay>,
    notice: MessageWriter<'w, Notice>,
    play: MessageWriter<'w, PlaySound>,
    mend: MessageWriter<'w, Mend>,
}
impl Tell<'_> {
    fn answer(&mut self, text: String) {
        self.notice.write(Notice { text, big: false, answer: true });
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Keys<'w> {
    pressed: ResMut<'w, Pressed>,
    line: ResMut<'w, Prompt>,
}
impl Keys<'_> {
    /// Shows it, and is true when nothing more urgent has the key.
    fn offer(&mut self, text: &str) -> bool {
        self.line.offer(RANK, text);
        self.line.text == text
    }
    /// One press does one thing.
    fn tapped(&mut self, text: &str) -> bool {
        self.offer(text);
        self.pressed.takes(Action::Interact, &self.line, text)
    }
}

type Filled = (Entity, &'static Body, &'static Vehicle, &'static mut Tank);
type Broken = (Entity, &'static Body, &'static Vehicle, &'static Ails);
fn beside(body: &Body, p: Vec2) -> f32 {
    stations::beside(flat(body.at), body.yaw, Vec2::new(body.half.x, body.half.z), p)
}
fn stands(body: &Body) -> bool {
    body.velocity.length() < STANDS
}

pub(super) fn serve(
    mut commands: Commands,
    mut fuel: ResMut<Fuel>,
    (clock, uses, wallet): (Res<Clock>, Res<Uses>, Res<Wallet>),
    (mut can, mut pouring, mut fixing): (ResMut<Can>, ResMut<Pouring>, ResMut<Fixing>),
    player: Query<(&Body, &Act, Option<&Seated>, Has<Dead>), With<Player>>,
    mut cars: Query<Filled, Without<Player>>,
    broken: Query<Broken, (Without<Player>, Without<OffRoad>)>,
    mut keys: Keys,
    mut tell: Tell,
) {
    let Ok((me, act, seated, dead)) = player.single() else { return };
    let here = flat(me.at);
    let able = uses.0 && !dead && !matches!(act, Act::Cuffed | Act::HandsUp | Act::Limp);
    if dead || *act == Act::Cuffed {
        fuel.can = false;
    }
    can.set_if_neq(Can(fuel.can && uses.0 && seated.is_none()));
    let (poured, fixed) = (std::mem::take(&mut fuel.poured), std::mem::take(&mut fuel.fixed));
    fixing.set_if_neq(Fixing(None));

    if let Some(mut hose) = fuel.hose.take() {
        let mut on = false;
        let p = STATIONS[hose.station].pump(hose.pump);
        if let Ok((_, body, _, mut tank)) = cars.get_mut(hose.car)
            && able
            && !fuel.fires.is_shut(hose.station)
            && stands(body)
            && beside(body, p) < HOSE + 0.4
            && here.distance(p) < LEAVES
        {
            let more = hose.filling.runs(tank.full, tank.room(), wallet.funds(), clock.dt);
            tank.litres += more;
            // Nothing runs while the game stands still.
            on = more > 0.0 && tank.room() > 0.01 || clock.dt == 0.0;
            if on && keys.pressed.focus == Focus::Game {
                on = !keys.tapped(&format!("E  STOP · {:.0} L · ${}", hose.filling.litres, hose.filling.costs()));
            }
        }
        if on {
            fuel.hose = Some(hose);
            return;
        }
        commands.entity(hose.car).try_remove::<Stalled>();
        let costs = hose.filling.costs().min(wallet.funds());
        if costs > 0 {
            tell.pay.write(Pay { amount: -costs, why: format!("Fuel · {:.0} L", hose.filling.litres) });
            tell.play.write(sound("click", Vec3::new(p.x, 1.2, p.y), 0.7));
        }
    }
    if !able || keys.pressed.focus != Focus::Game {
        pouring.set_if_neq(Pouring(None));
        return;
    }
    if seated.is_none()
        && !fuel.can
        && let Some(done) = at_work(&mut fuel, here, fixed, clock.dt, &broken, wallet.funds(), &mut keys, &mut tell)
    {
        fixing.set_if_neq(Fixing(done));
        pouring.set_if_neq(Pouring(None));
        return;
    }
    let mut pours = None;
    let at_pumps = at_pump(&mut fuel, here, seated, &cars, wallet.funds(), &mut keys, &mut tell);
    if !at_pumps && fuel.can && seated.is_none() {
        // The nearest that has room for it.
        let near = cars.iter().filter(|(_, b, v, t)| v.shape > 0.0 && t.room() >= WORTH && stands(b));
        let near = near.map(|(e, b, ..)| (e, beside(b, here))).filter(|c| c.1 < BESIDE);
        if let Some((e, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1))
            && keys.offer("HOLD E  POUR THE CAN IN")
            && keys.pressed.is(Action::Interact)
        {
            keys.pressed.just.retain(|a| *a != Action::Interact);
            fuel.poured = poured + clock.dt;
            pours = Some((fuel.poured / POURS).min(1.0));
            if fuel.poured >= POURS
                && let Ok((_, body, _, mut tank)) = cars.get_mut(e)
            {
                tank.litres = (tank.litres + CAN).min(tank.full);
                (fuel.can, fuel.poured, pours) = (false, 0.0, None);
                commands.entity(e).try_remove::<Stalled>();
                tell.play.write(sound("click", body.at + Vec3::Y, 0.7));
                tell.answer(format!("The can is empty · {:.0} of {:.0} L in the tank", tank.litres, tank.full));
            }
        }
    }
    pouring.set_if_neq(Pouring(pours));
}

/// Beside a car at the station whose engine or tyres are bad. `None` when there is none, or no money for it, so that the key is free;
/// else how far the work is, if it is going on.
#[allow(clippy::too_many_arguments)]
fn at_work(
    fuel: &mut Fuel,
    here: Vec2,
    fixed: f32,
    dt: f32,
    cars: &Query<Broken, (Without<Player>, Without<OffRoad>)>,
    cash: i64,
    keys: &mut Keys,
    tell: &mut Tell,
) -> Option<Option<f32>> {
    let (station, off) = stations::nearest(here);
    if off > stations::REACH + LOT || fuel.fires.is_shut(station) {
        return None;
    }
    let mends = |v: &Vehicle| v.shape > 0.0 && !v.on_fire && !v.pedalled() && v.keeper != Keeper::Police;
    let near = cars.iter().filter(|(_, b, v, _)| mends(v) && stands(b));
    let near = near.filter_map(|(e, b, _, a)| Some((e, b, parts(a.engine, a.flats)?, beside(b, here))));
    let (car, body, costs, _) = near.filter(|c| c.3 < BESIDE).min_by(|a, b| a.3.total_cmp(&b.3))?;
    stations::pump_at(station, LOT, |p| beside(body, p))?;
    if cash < costs {
        return None;
    }
    if !keys.offer(&format!("HOLD E  FIX ENGINE AND TYRES · ${costs}")) || !keys.pressed.is(Action::Interact) {
        return Some(None);
    }
    keys.pressed.just.retain(|a| *a != Action::Interact);
    fuel.fixed = fixed + dt;
    if fixed == 0.0 || (fixed / 1.4) as i32 != (fuel.fixed / 1.4) as i32 {
        tell.play.write(sound("wrench", body.at + Vec3::Y * 0.6, 0.7));
    }
    if fuel.fixed < FIXES {
        return Some(Some(fuel.fixed / FIXES));
    }
    fuel.fixed = 0.0;
    tell.mend.write(Mend(car));
    tell.pay.write(Pay { amount: -costs, why: "Parts for the car".into() });
    tell.answer("Engine and tyres are good again · the dents are for the workshop".into());
    Some(None)
}

/// The player is at a pump, in a car or beside one. True when the key belongs to it.
fn at_pump(
    fuel: &mut Fuel,
    here: Vec2,
    seated: Option<&Seated>,
    cars: &Query<Filled, Without<Player>>,
    cash: i64,
    keys: &mut Keys,
    tell: &mut Tell,
) -> bool {
    let (station, off) = stations::nearest(here);
    if off > stations::REACH {
        return false;
    }
    let s = &STATIONS[station];
    let found = if let Some(seated) = seated {
        let mine = cars.get(seated.car).ok().filter(|(_, b, ..)| seated.seat == 0 && stands(b));
        mine.and_then(|(e, b, ..)| Some((stations::pump_at(station, HOSE, |p| beside(b, p))?, Some(e))))
    } else {
        stations::pump_at(station, BESIDE, |p| p.distance(here)).map(|i| {
            let near = cars.iter().filter(|(_, b, v, _)| v.shape > 0.0 && stands(b)).map(|(e, b, ..)| (e, beside(b, s.pump(i))));
            (i, near.filter(|c| c.1 < HOSE).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0))
        })
    };
    let Some((pump, car)) = found else { return false };
    if fuel.fires.is_shut(station) {
        keys.offer("SHUT AFTER THE FIRE");
        return true;
    }
    if let Some((car, body, _, tank)) = car.and_then(|c| cars.get(c).ok())
        && tank.room() >= WORTH
    {
        if cash <= 0 {
            keys.offer("NO MONEY FOR FUEL");
        } else if keys.tapped(&format!("E  FILL UP · {} A LITRE", a_litre(s.cents))) {
            fuel.hose = Some(Hose { car, station, pump, filling: Filling { cents: s.cents, litres: 0.0 } });
            tell.play.write(sound("metal_light", body.at + Vec3::Y, 0.5));
        }
        return true;
    }
    if seated.is_some() || fuel.can {
        return false;
    }
    if cash < CAN_COSTS {
        keys.offer(&format!("A CAN OF FUEL COSTS ${CAN_COSTS}"));
    } else if keys.tapped(&format!("E  BUY A CAN OF FUEL · ${CAN_COSTS}")) {
        fuel.can = true;
        tell.pay.write(Pay { amount: -CAN_COSTS, why: "Can of fuel".into() });
        tell.play.write(sound("metal_light", s.box_of(pump), 0.6));
    }
    true
}
