//! Joins the theft of cars: which cars are guarded and how, the hands at their locks, what the street hears and sees of it, the
//! workshop that sells the tools, and the tracker that tells the police.

use super::{leisure, rob, tools, water};
use crate::{core::Between, doors::Entering};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_combat::wants::HandsFull;
use oc_contract::*;
use oc_economy::{
    dialog::Row,
    plugin::{Blare, Mine, Parked},
    wants as economy,
};
use oc_figures::wants as figures;
use oc_hideouts::wants::Carries;
use oc_hud::wants::{Bar, Bars, Bit, GameCard, Settings, Tone};
use oc_people::wants::Masked;
use oc_police::wants as police;
use oc_theft::{
    games::{Ease, Ink, Part, Sign},
    kit::{self, Tool},
    locks::{Guard, Tracker},
    plugin::Theft,
    wants::*,
};
use oc_vehicles::damage::Damage;
use oc_water::wants::Swimmer;
use std::collections::HashMap;

pub struct TheftJoin;
impl Plugin for TheftJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Case>()
            .add_systems(Update, (guards, given, easier, places, lift, pose).chain().in_set(Between::Begin))
            .add_systems(Update, pull_out.in_set(Phase::Think))
            .add_systems(Update, at_the_wheel.after(water::figures).in_set(Phase::Move))
            .add_systems(Update, (spent, noises, eyes, traced, sold, car_only).chain().in_set(Phase::React).run_if(resource_exists::<Town>))
            .add_systems(Update, board.in_set(Phase::Show).after(leisure::card));
    }
}

// ---- which cars ---------------------------------------------------------------------------------------------------------

/// Every parked car is guarded as its model says.
fn guards(
    mut commands: Commands,
    (off, clock): (Res<NoGuards>, Res<Clock>),
    mut parked: Query<(Entity, &Vehicle, &mut Parked, Option<&OffRoad>), Without<Guarded>>,
) {
    if off.0 {
        return;
    }
    for (car, v, mut p, off_road) in &mut parked {
        if v.model.is_empty() || off_road.is_some() || v.pedalled() {
            continue;
        }
        let seed = (p.slot as u32).wrapping_mul(0x9e37_79b9) ^ clock.day.wrapping_mul(0x85eb_ca6b);
        let guard = Guard::of(&v.model, seed, !p.locked);
        // From here on this crate's guard decides; a crash still wakes the alarm there.
        (p.locked, p.alarmed) = (guard.locked, guard.alarm);
        let mut e = commands.entity(car);
        e.try_insert(Guarded(guard));
        if guard.signs(false) > 0 {
            e.try_insert(Unstarted);
        }
    }
}

/// Somebody else took it: whoever has the wheel has it running, and it is theirs to be taken from.
fn given(
    mut commands: Commands,
    mut got_in: MessageReader<GotIn>,
    player: Query<(), With<Player>>,
    lost: Query<Entity, (With<Unstarted>, Without<Guarded>)>,
) {
    for e in got_in.read().filter(|e| e.seat == 0 && !player.contains(e.who)) {
        if let Ok(mut car) = commands.get_entity(e.car) {
            car.try_remove::<(Guarded, Unstarted)>();
        }
    }
    for car in &lost {
        commands.entity(car).try_remove::<Unstarted>();
    }
}

fn easier(settings: Option<Res<Settings>>, mut easier: ResMut<Easier>) {
    if let Some(s) = settings {
        easier.set_if_neq(Easier([Ease::None, Ease::Wide, Ease::Hold][s.locks.min(2)]));
    }
}

/// Where the player's hands are.
fn places(
    player: Query<(Option<&Entering>, Option<&Seated>), With<Player>>,
    cars: Query<(&Body, Has<Unstarted>)>,
    mut hands: ResMut<AtLock>,
) {
    let there = |car: Entity, place: Place, local: Vec3| {
        let (body, dead) = cars.get(car).ok()?;
        let at = body.at + Quat::from_rotation_y(body.yaw) * (local * Vec3::new(body.half.x, 1.0, 1.0));
        (place == Place::Door || dead).then_some(At { car, place, at })
    };
    let now = player.single().ok().and_then(|(enters, sits)| match (enters, sits) {
        (Some(e), _) => there(e.car, Place::Door, Vec3::new(e.at_lock()?, 0.95, 0.0)),
        (_, Some(s)) if s.seat == 0 => there(s.car, Place::Wheel, Vec3::new(0.4, 0.8, 0.4)),
        _ => None,
    });
    hands.set_if_neq(AtLock(now));
}

// ---- the hands ----------------------------------------------------------------------------------------------------------

type Me = (Entity, Option<&'static figures::Holds>, Has<HandsFull>, Has<Swimmer>, Has<Carries>);

/// In front of whoever stands at the door: left hand, right hand.
fn grip(w: &Working, now: f64) -> figures::Holds {
    // Whoever feels for a lock never holds quite still.
    let stir = (now as f32 * 9.0).sin() * 0.012;
    match tools::gear(w) {
        Some(gear) => tools::grip(gear, stir),
        None if w.tool == Some(Tool::Blow) => figures::Holds {
            hands: [Vec3::new(0.2, 1.02, 0.3), Vec3::new(-0.2, 1.2 + 0.4 * w.raised, 0.42 - 0.34 * w.raised)],
            fists: true,
            bent: false,
        },
        None => tools::grip(Gear::Pick, stir),
    }
}

/// Weapons stay away while the hands are at a lock, and the hands are where the lock is.
fn pose(
    mut commands: Commands,
    (working, pulls, clock): (Res<Working>, Res<Case>, Res<Clock>),
    player: Query<Me, With<Player>>,
    mut lent: Local<bool>,
) {
    let Ok((me, holds, full, swims, carries)) = player.single() else { return };
    let new = match working.place {
        Some(Place::Door) => Some(grip(&working, clock.seconds)),
        _ if pulls.pulls.is_some() || working.place.is_none() && !working.title.is_empty() => {
            Some(grip(&Working { gear: working.gear, ..default() }, clock.seconds))
        }
        _ => None,
    };
    if let Some(new) = new {
        *lent = true;
        if holds != Some(&new) {
            commands.entity(me).try_insert(new);
        }
        if !full {
            commands.entity(me).try_insert(HandsFull);
        }
    } else if std::mem::take(&mut *lent) {
        commands.entity(me).try_remove::<figures::Holds>();
        if !swims && !carries {
            commands.entity(me).try_remove::<HandsFull>();
        }
    }
}

/// At the wheel the hands are under it.
fn at_the_wheel(working: Res<Working>, clock: Res<Clock>, mut rider: Query<&mut figures::Rides, (With<Player>, With<Seated>)>) {
    if working.place != Some(Place::Wheel) {
        return;
    }
    if let Ok(mut rides) = rider.single_mut() {
        let stir = (clock.seconds as f32 * 7.0).sin() * 0.015;
        let hand = |x: f32, y: f32| rides.seat + rides.turn * Vec3::new(x, y, 0.42);
        rides.hands = [hand(0.12, 0.12 + stir), hand(-0.06, 0.14 - stir)];
        rides.torso_lean = rides.torso_lean.max(0.22);
    }
}

/// What the lock looks like from here, on the HUD.
pub fn board(working: Res<Working>, mut card: ResMut<GameCard>, mut ours: Local<bool>) {
    if working.title.is_empty() {
        if std::mem::take(&mut *ours) && !card.board.is_empty() {
            *card = GameCard::default();
        }
        return;
    }
    *ours = true;
    let tone = |ink: Ink| match ink {
        Ink::Frame => Tone::Faint,
        Ink::Hand => Tone::Plain,
        Ink::Near => Tone::Warm,
        Ink::Good => Tone::Good,
        Ink::Bad => Tone::Bad,
    };
    let mark = |p: &Part| match *p {
        Part::Box { at, size, ink } => Bit { at, size: Some(size), way: 0, tone: tone(ink) },
        Part::Arrow { at, sign, ink } => {
            let way = match sign {
                Sign::Up => 0,
                Sign::Right => 1,
                Sign::Down => 2,
                Sign::Left => 3,
            };
            Bit { at, size: None, way, tone: tone(ink) }
        }
    };
    card.set_if_neq(GameCard {
        title: working.title.clone(),
        hint: working.hint.clone(),
        board: working.parts.iter().map(mark).collect(),
        beside: true,
        ..default()
    });
}

// ---- the street ---------------------------------------------------------------------------------------------------------

/// Whoever is this near and looks may wonder.
const NEAR: f32 = 18.0;
/// How often they look, and how long until one sign is forgotten.
const LOOKS: f64 = 0.25;
const FORGETS: f64 = 5.0;
/// Whoever ran up to the car within this time is remembered for it.
const RAN: f64 = 4.0;
const RUNS: f32 = 5.0;
/// Signs until somebody calls.
const CALLS: f32 = 3.0;

/// The car the player is at, and what the street has seen of it.
#[derive(Resource, Default)]
pub struct Case {
    car: Option<Entity>,
    /// It is reported, or done before everybody's eyes: once for each car.
    crime: bool,
    witnesses: HashMap<Entity, Witness>,
    /// Signs since the last look.
    signs: f32,
    looked: f64,
    ran: f64,
    /// The tracker of this car is being taken out: so many seconds of it are done.
    pulls: Option<(Entity, f32)>,
}
#[derive(Clone, Copy, Debug, Default)]
struct Witness {
    points: f32,
    last: f64,
    said: f32,
}
impl Case {
    fn of(&mut self, car: Entity) {
        if self.car != Some(car) {
            let ran = self.ran;
            *self = Case { car: Some(car), ran, ..default() };
        }
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    sound: MessageWriter<'w, PlaySound>,
    effect: MessageWriter<'w, Effect>,
    ring: MessageWriter<'w, economy::Ring>,
    crime: MessageWriter<'w, Crime>,
    notice: MessageWriter<'w, Notice>,
    say: MessageWriter<'w, Say>,
}
impl Out<'_> {
    fn play(&mut self, name: &str, at: Vec3, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
    }
    fn note(&mut self, text: &str) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
}

/// An alarm that is on cannot be woken, whatever set it off. Once it is quiet, and the car still locked, it is ready again.
fn spent(mut cars: Query<&mut Guarded>, on: Query<Entity, Added<Blare>>, mut quiet: RemovedComponents<Blare>) {
    for (car, ready) in quiet.read().map(|e| (e, true)).chain(on.iter().map(|e| (e, false))) {
        if let Ok(mut g) = cars.get_mut(car) {
            g.0.alarm = ready && g.0.locked;
        }
    }
}

/// What was done to the car is heard, stays on it, and wakes its alarm.
fn noises(
    mut done: MessageReader<Done>,
    mut case: ResMut<Case>,
    player: Query<(Entity, &Body), With<Player>>,
    mut cars: Query<(&Body, Option<&mut Parked>, Option<&mut Damage>, Option<&Guarded>)>,
    mut out: Out,
) {
    let Ok((me, my)) = player.single() else { return };
    for d in done.read() {
        case.of(d.car);
        let Ok((body, parked, damage, guarded)) = cars.get_mut(d.car) else { continue };
        let mut openly = false;
        match d.what {
            What::Smashed => {
                out.effect.write(Effect { kind: Fx::Glass, at: d.at + Vec3::Y * 0.25, way: Vec3::Y, size: 0.5 });
                out.play("glass", d.at, 1.0, 1.0);
                if let Some(mut damage) = damage {
                    // Front, rear, left, right.
                    let left = (Quat::from_rotation_y(-body.yaw) * (d.at - body.at)).x > 0.0;
                    let pane = if left { 2 } else { 3 };
                    damage.glass[pane] = true;
                    damage.breaks.panes |= 1 << pane;
                    damage.version += 1;
                }
                openly = true;
            }
            What::Opened => out.play("click", d.at, 0.8, 0.8),
            What::Slipped => out.play("click", d.at, 0.7, 0.5),
            What::Snapped => out.play("click", d.at, 0.9, 1.7),
            What::Coughs => {
                out.play("starter", d.at, 0.8, 0.75);
                openly = true;
            }
            What::Started { forced } => {
                out.play("starter", d.at, 1.0, 1.0);
                if !case.crime && !forced && guarded.is_some_and(|g| g.0.grade > 0) && case.witnesses.values().all(|w| w.points <= 0.0) {
                    out.note("NOBODY HAS NOTICED");
                }
            }
            What::LeftIt => {}
        }
        if let Some(mut p) = parked
            && matches!(d.what, What::Smashed | What::Opened)
        {
            // The door is open: whoever sits down now breaks nothing any more.
            (p.locked, p.alarmed) = (false, false);
        }
        if matches!(d.what, What::Slipped | What::Snapped) {
            case.signs += 1.0;
        }
        if d.alarm {
            out.ring.write(economy::Ring { car: d.car, by: Some(me) });
        }
        if openly && !std::mem::replace(&mut case.crime, true) {
            out.crime.write(Crime { kind: CrimeKind::CarTheft, by: me, victim: None, at: my.at });
        }
    }
}

type Passer = (Entity, &'static Body, &'static Person, &'static Owner, &'static Act);

/// Who sees somebody at a lock. A steady hand looks like the owner's; a mask, a run and a tool that slips do not. An officer who sees
/// a tool at a lock knows what it is.
fn eyes(
    (clock, town, working): (Res<Clock>, Res<Town>, Res<Working>),
    masked: Option<Res<Masked>>,
    mut case: ResMut<Case>,
    player: Query<(Entity, &Body), With<Player>>,
    people: Query<Passer, (Without<Player>, Without<Dead>)>,
    hands: Res<AtLock>,
    mut out: Out,
) {
    let Ok((me, my)) = player.single() else { return };
    let now = clock.seconds;
    if my.velocity.with_y(0.0).length() > RUNS {
        case.ran = now;
    }
    let (Some(at), Some(Place::Door)) = (hands.0, working.place) else { return };
    case.of(at.car);
    if case.crime || now < case.looked + LOOKS {
        return;
    }
    case.looked = now;
    let case = &mut *case;
    let signs = std::mem::take(&mut case.signs);
    let first = f32::from(masked.is_some_and(|m| m.0)) + if now - case.ran < RAN { 1.0 } else { 0.0 };
    let mut called = false;
    for (who, body, person, owner, act) in &people {
        let to = my.at - body.at;
        let far = to.length();
        let officer = person.role == Role::Officer;
        if far > if officer { 1.5 * NEAR } else { NEAR }
            || !officer && owner.0 != "people"
            || matches!(act, Act::Limp | Act::Cuffed | Act::Cower)
        {
            continue;
        }
        let ahead = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos());
        let eye = body.at + Vec3::Y * 1.6;
        let line = my.at + Vec3::Y * 1.3 - eye;
        let sees = to.normalize_or_zero().dot(ahead) > 0.15
            && town.solids.sweep(eye, line.normalize_or_zero(), line.length(), 0.0) >= line.length() - 0.1;
        if !sees {
            continue;
        }
        if officer {
            called = working.tool.is_some();
            if called {
                out.say.write(Say { who: "Officer".into(), text: "Step away from that car!".into(), seconds: 2.5, kind: Spoken::Street });
                break;
            }
            continue;
        }
        let new = Witness { points: first + signs, last: now, said: 0.0 };
        let w = case.witnesses.entry(who).or_insert(new);
        if signs > 0.0 && w.last < now {
            (w.points, w.last) = (w.points + signs, now);
        } else if w.points > 0.0 && now - w.last > FORGETS {
            (w.points, w.last) = (w.points - 1.0, now);
        }
        if w.points > w.said {
            w.said = w.points;
            let text = match w.points {
                p if p >= CALLS => "Thief! I am calling the police!",
                p if p >= 2.0 => "Hey! Is that your car?",
                _ => "Hm?",
            };
            out.say.write(Say { who: "Passer-by".into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
        }
        called |= w.points >= CALLS;
    }
    if called {
        case.crime = true;
        out.crime.write(Crime { kind: CrimeKind::CarTheft, by: me, victim: None, at: my.at });
    }
}

fn car_only(police: Res<police::CarOnly>, mut wardrobe: ResMut<oc_wardrobe::wants::CarOnly>) {
    wardrobe.set_if_neq(oc_wardrobe::wants::CarOnly(police.0));
}

// ---- the tracker and the workshop ---------------------------------------------------------------------------------------

fn traced(
    mut told: MessageReader<Traced>,
    player: Query<&Seated, With<Player>>,
    mut tell: MessageWriter<police::Traced>,
    mut notice: MessageWriter<Notice>,
    mut said: Local<Option<Entity>>,
) {
    for t in told.read() {
        let driven = player.single().is_ok_and(|s| s.car == t.car);
        tell.write(police::Traced { car: t.car, driven });
        if driven && said.replace(t.car) != Some(t.car) {
            let text = "THE TRACKER TELLS THE POLICE WHERE YOU ARE";
            notice.write(Notice { text: text.into(), big: false, answer: false });
        }
    }
}

/// The workshop takes a tracker out for this.
const TAKEN_OUT: i64 = 75;
const BY_HAND: &str = "E  TAKE THE TRACKER OUT";
/// Seconds it takes the player alone, and how near they have to stay.
const WORK: f32 = 6.0;
const REACH: f32 = 1.3;

fn tools() -> [(&'static str, Tool, i64, &'static str); 3] {
    [
        ("theft-bar", Tool::Bar, kit::BAR, "Slides down beside the window. Opens plain locks"),
        ("theft-picks", Tool::Pick, kit::PICKS, "Three in a pack. They break if twisted too hard"),
        ("theft-reader", Tool::Reader, kit::READER, "Answers a coded lock, at the door and at the wheel"),
    ]
}

/// What Slant Motor Works sells under the counter.
fn lift(
    (theft, gear): (Res<Theft>, Res<rob::Robberies>),
    off: Res<NoGuards>,
    player: Query<&Seated, With<Player>>,
    cars: Query<&Guarded>,
    mut lift: ResMut<economy::Lift>,
) {
    let tracked = player.single().ok().and_then(|s| cars.get(s.car).ok()).is_some_and(|g| g.0.tracker.fitted());
    let mut rows = Vec::new();
    if tracked {
        rows.push(Row::new("theft-tracker", "Take the tracker out", TAKEN_OUT).note("Nobody hears from this car again"));
    }
    if !off.0 {
        rows.extend(tools().map(|(id, tool, price, note)| {
            let name = if tool == Tool::Pick { "Lock picks" } else { tool.name() };
            Row::new(id, name, price).note(note).refused(theft.kit.refusal(tool))
        }));
        rows.extend(gear.for_sale());
    }
    lift.set_if_neq(economy::Lift { rows, tracked });
}

fn sold(
    mut sold: MessageReader<economy::LiftSold>,
    mut cars: Query<&mut Guarded>,
    mut bought: MessageWriter<Bought>,
    mut gear: ResMut<rob::Robberies>,
) {
    for s in sold.read() {
        if s.id == "theft-tracker" {
            if let Ok(mut g) = cars.get_mut(s.car) {
                g.0.tracker = Tracker::None;
            }
        } else if let Some(t) = tools().iter().find(|t| t.0 == s.id) {
            bought.write(Bought(t.1));
        } else {
            gear.bought(&s.id);
        }
    }
}

type Tracked = (Entity, &'static Body, &'static Vehicle, &'static mut Guarded, Has<Mine>);

/// Beside a car that tells where it is one can pull the thing out oneself, with time and a car that stands.
fn pull_out(
    clock: Res<Clock>,
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    mut case: ResMut<Case>,
    player: Query<(&Body, &Act), (With<Player>, Without<Seated>, Without<Entering>, Without<Dead>)>,
    mut cars: Query<Tracked>,
    mut bars: ResMut<Bars>,
    mut out: Out,
) {
    const KEY: &str = "tracker";
    let near = |my: &Body, body: &Body| {
        let at = Quat::from_rotation_y(-body.yaw) * (my.at - body.at);
        (at.xz().abs() - body.half.xz()).max(Vec2::ZERO).length() < REACH && at.y.abs() < 1.0
    };
    let told = |t: Tracker| matches!(t, Tracker::Wakes(_) | Tracker::Awake(_));
    let me = player.single().ok().filter(|(_, act)| **act == Act::Move);
    let car = me.and_then(|(my, _)| {
        cars.iter_mut().find(|(_, body, v, g, _)| {
            told(g.0.tracker) && v.seats.iter().all(Option::is_none) && body.velocity.length() < 0.3 && near(my, body)
        })
    });
    let still = me.is_some_and(|(my, _)| my.velocity.with_y(0.0).length() < 0.6);
    let was = case.pulls.take();
    let now = car.and_then(|(car, body, _, mut guard, _)| {
        let done = match was {
            Some((c, t)) if c == car && still => t + clock.dt,
            _ => {
                prompt.offer(20, BY_HAND);
                if !pressed.takes(Action::Interact, &prompt, BY_HAND) {
                    return None;
                }
                0.0
            }
        };
        if done < WORK {
            return Some((car, done));
        }
        guard.0.tracker = Tracker::None;
        out.play("click", body.at + Vec3::Y * 0.6, 0.9, 1.2);
        out.note("THE TRACKER IS OUT");
        None
    });
    if now.is_some() || was.is_some() {
        match now {
            Some((_, t)) => _ = bars.0.insert(KEY, Bar { text: "TAKING THE TRACKER OUT".into(), fill: t / WORK, good: true }),
            None => _ = bars.0.remove(KEY),
        }
    }
    if case.pulls != now {
        case.pulls = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alarm_that_a_crash_set_off_is_not_there_for_the_lock() {
        let mut app = App::new();
        app.add_systems(Update, spent);
        let mut armed = Guard::of("sedan", 1, false);
        armed.alarm = true;
        let [quiet, loud] = [0, 1].map(|_| app.world_mut().spawn(Guarded(armed)).id());
        app.world_mut().entity_mut(loud).insert(Blare::default());
        app.update();
        let alarm = |app: &App, car| app.world().get::<Guarded>(car).unwrap().0.alarm;
        assert!(alarm(&app, quiet) && !alarm(&app, loud));
        app.world_mut().entity_mut(loud).remove::<Blare>();
        app.update();
        assert!(alarm(&app, loud), "quiet again, it is ready for the next one");
    }

    #[test]
    fn the_dealer_calls_a_car_what_its_door_does() {
        use oc_economy::dealer::{BIKES, CATALOGUE, STANDS};
        let sold = STANDS.map(|s| s.0).into_iter().chain(CATALOGUE.map(|c| c.0)).chain(BIKES.map(|b| b.0));
        for facts in sold.filter_map(oc_vehicles::facts::find) {
            assert_eq!(oc_economy::dealer::name_of(facts.id), facts.name);
        }
    }
}
