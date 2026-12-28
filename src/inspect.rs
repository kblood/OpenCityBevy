//! Cars looked over: what is under the bonnet, and what the scanner on the phone says a car is worth and how it is guarded. The
//! figures are measured by driving the very model on a flat road, so they are what the player will feel, wear and tuning included.

use crate::{
    car::{self, Car, Worn},
    core::{Built, Fleet},
};
use bevy::prelude::*;
use oc_bodywork::{BONNET, wants as bodywork};
use oc_contract::*;
use oc_economy::{
    dealer,
    plugin::{Garaged, Holdings, Mine, Parked},
};
use oc_fuel::{plugin::Tank, tank, wants::Uses};
use oc_hud::wants::GameCard;
use oc_missions::wants::{AppOpened, PhoneApp, PhoneApps};
use oc_vehicles::{damage::Damage, facts, wants::Crooked};
use oc_workshop::{tune::Tune, wants::Tuned};

const APP: &str = "scanner";
const OPEN: &str = "E  OPEN THE BONNET";
const SHUT: &str = "E  SHUT THE BONNET";
const LOCKED: &str = "THE BONNET OPENS FROM INSIDE · THE CAR IS LOCKED";
/// Below what a boot offers.
const RANK: u8 = 21;
/// How far from the nose one reaches the bonnet, and where it falls shut behind whoever leaves.
const REACH: f32 = 1.2;
const LEAVES: f32 = 2.4;
/// The scanner reads a car this far from the player, near the middle of the picture, held there for so many seconds.
const FAR: f32 = 14.0;
const TAKES: f32 = 0.7;
const KMH: f32 = 3.6;

pub struct InspectPlugin;
impl Plugin for InspectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Looking>().add_message::<AppOpened>().init_resource::<PhoneApps>();

        app.add_systems(Update, row.in_set(crate::core::Between::Begin));
        app.add_systems(
            Update,
            (bonnet, scan).chain().in_set(bodywork::AtCar).run_if(resource_exists::<Fleet>).run_if(crate::core::playing),
        );
        app.add_systems(Update, show.in_set(Phase::Show).after(crate::join::leisure::card));
    }
}

#[derive(Resource, Default)]
struct Looking {
    bonnet: Option<Entity>,
    /// The scanner is in the player's hand, and has had this car before it for so long.
    scans: bool,
    aims: Option<(Entity, f32)>,
    /// Heading and text of the card.
    card: Option<(String, String, &'static str)>,
    /// Measured once for a car in the state it is in.
    known: Option<(Entity, u32, Figures)>,
}

// ---- figures ------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figures {
    /// m/s.
    pub top: f32,
    /// Seconds from standing to 100 km/h, for one that gets there.
    pub hundred: Option<f32>,
    /// Metres from 100 km/h, or from its top speed, to a stand.
    pub stops: f32,
    pub horses: f32,
}

/// Drives a car on a flat dry road: flat out until it gains nothing more, and then on the brakes.
pub fn measure(model: &car::Model, damage: &Damage, tune: &Tune) -> Figures {
    const DT: f32 = 1.0 / 60.0;
    let facts = facts::of(&model.id);
    let mut car = Car::new(Vec3::ZERO, 0.0);
    let step = |car: &mut Car, drive: f32, tick: u32| {
        let (worn, fitted) = (damage.handling(facts, tick), tune.drive(0.0, car.speed()));
        car.grip = worn.grip * fitted.grip;
        // Somebody holds it straight.
        car.worn = Worn { power: worn.power * fitted.power, top: worn.top, drag: worn.drag, bite: fitted.bite, ..Worn::default() };
        car.drive(model, car::Pedals { drive, ..default() }, DT);
        car.speed()
    };
    let (mut top, mut hundred, mut before, mut braked) = (0.0_f32, None, 0.0, Car::new(Vec3::ZERO, 0.0));
    for tick in 0..60 * 90 {
        let speed = step(&mut car, 1.0, tick);
        top = top.max(speed);
        if hundred.is_none() {
            braked = car.clone();
            hundred = (speed * KMH >= 100.0).then_some((tick + 1) as f32 * DT);
        }
        // Two seconds bring nothing: that is all there is.
        if tick % 120 == 119 {
            if top - before < 0.05 {
                break;
            }
            before = top;
        }
    }
    let from = braked.position;
    for tick in 0..60 * 20 {
        if step(&mut braked, -1.0, tick) < 0.7 {
            break;
        }
    }
    let power = damage.handling(facts, u32::MAX).power * tune.drive(0.0, 0.0).power;
    Figures { top, hundred, stops: braked.position.distance(from), horses: model.horses() * power }
}

/// What stands on the card under an open bonnet; the most telling first, as a small picture shows only the first lines.
fn engine(model: &car::Model, f: &Figures, damage: &Damage, tune: &Tune, tank: Option<(f32, f32)>) -> String {
    let t = &model.tuning;
    let mut lines = vec![format!("Top speed {:.0} km/h", f.top * KMH)];
    lines.push(f.hundred.map_or("Never gets to 100 km/h".into(), |s| format!("0-100 km/h in {s:.1} s")));
    lines.push(match tank {
        Some((litres, full)) => {
            format!("Fuel {litres:.0} of {full:.0} l, about {:.0} km", litres / tank::of(&model.id).per_km())
        }
        None => "No fuel gauge".into(),
    });
    let wheels = match t.rear_drive {
        r if r > 0.9 => "rear-wheel drive",
        r if r < 0.1 => "front-wheel drive",
        _ => "four-wheel drive",
    };
    lines.push(format!("{:.0} hp, {wheels}", f.horses));
    lines.push(format!("Weight {:.0} kg", t.mass));
    lines.push(format!("Stops in {:.0} m", f.stops));
    let engine = match damage.engine {
        _ if damage.dead() => "dead".into(),
        e => format!("{:.0} %", (1.0 - e) * 100.0),
    };
    lines.push(format!("Engine {engine}, body {:.0} %", damage.shape() * 100.0));
    let fitted =
        [("engine", tune.engine), ("boost", tune.boost), ("brakes", tune.brakes), ("springs", tune.suspension), ("armour", tune.armour)];
    let fitted: Vec<String> = fitted.iter().filter(|p| p.1 > 0).map(|(what, n)| format!("{what} {n}")).collect();
    lines.push(if fitted.is_empty() { "Nothing tuned".into() } else { format!("Tuned: {}", fitted.join(", ")) });
    lines.join("\n")
}

/// What the scanner says of a car.
struct Scanned<'a> {
    offer: dealer::Offer<'a>,
    parked: Option<Parked>,
    guard: Option<oc_theft::locks::Guard>,
    driven: bool,
}
fn security(s: &Scanned) -> String {
    let row = dealer::sale(&s.offer);
    let worth = match row.refusal {
        Some(why) => format!("No sale: {}", why.to_lowercase()),
        None => format!("Sells for ${}", row.price),
    };
    let papers = if s.offer.owned { "Your car, with papers" } else { "Not yours: half price" };
    if let Some(guard) = s.guard.filter(|_| !s.offer.owned && !s.driven) {
        return [worth, guard.tells(), papers.into(), shape(s)].join("\n");
    }
    let (locks, alarm) = match s.parked {
        _ if s.offer.owned => ("Locks: your key", "Alarm: knows you"),
        Some(p) => (if p.locked { "Locks: shut" } else { "Locks: OPEN" }, if p.alarmed { "Alarm: FITTED" } else { "Alarm: none" }),
        None if s.driven => ("Locks: open, driver inside", "Alarm: off while driven"),
        None => ("Locks: open", "Alarm: none"),
    };
    [&worth, locks, alarm, papers, &shape(s)].join("\n")
}
fn shape(s: &Scanned) -> String {
    format!("Condition {:.0} %, new ${}", s.offer.shape.clamp(0.0, 1.0) * 100.0, dealer::list_price(s.offer.model))
}

// ---- the player ---------------------------------------------------------------------------------------------------------

type Hero = (Entity, &'static Body, &'static Act, Has<Seated>, Has<Dead>);
type CarSeen = (
    (Entity, &'static Body, &'static Vehicle, &'static Motion, &'static Built),
    (Option<&'static Damage>, Option<&'static Tuned>, Option<&'static Tank>),
    (Option<&'static Parked>, Option<&'static Mine>, Option<&'static oc_theft::wants::Guarded>, Option<&'static Crooked>),
);

fn bonnet(
    mut looking: ResMut<Looking>,
    (fleet, shapes, clear, uses): (Res<Fleet>, Res<bodywork::Shapes>, Res<bodywork::KeptClear>, Res<Uses>),
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    player: Query<Hero, With<Player>>,
    cars: Query<CarSeen, (Without<Player>, Without<bodywork::Lying>)>,
    mut open: MessageWriter<bodywork::OpenPanel>,
    mut sounds: MessageWriter<PlaySound>,
) {
    looking.card = None;
    let was = looking.bonnet.take();
    let Ok((_, me, _, seated, dead)) = player.single() else { return };
    let here = Vec2::new(me.at.x, me.at.z);
    if seated || dead || clear.0.iter().any(|(at, reach)| at.distance_squared(here) < reach * reach) {
        return;
    }
    let nose = |((car, body, v, motion, _), ..): &<CarSeen as bevy::ecs::query::QueryData>::Item<'_, '_>| {
        let still = body.velocity.length_squared() < 0.25 && **motion != Motion::Guided && v.seats[0].is_none() && !v.on_fire;
        let there = shapes.0.get(&v.model).is_some_and(|s| s.plan.panels[BONNET].is_some());
        if !still || !there || (body.at.y - me.at.y).abs() > 0.6 {
            return None;
        }
        let at = Quat::from_rotation_y(-body.yaw) * (me.at - body.at);
        let far = Vec2::new((at.x.abs() - body.half.x * 0.7).max(0.0), at.z - body.half.z - 0.4).length();
        (far < if was == Some(*car) { LEAVES } else { REACH }).then_some(far)
    };
    let near = cars.iter().filter_map(|c| Some((nose(&c)?, c))).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, ((car, body, v, _, built), (damage, tuned, tank), (parked, .., crooked)))) = near else { return };
    if was != Some(car) {
        if parked.is_some_and(|p| p.locked) {
            prompt.offer(1, LOCKED);
            return;
        }
        prompt.offer(RANK, OPEN);
        if !pressed.takes(Action::Interact, &prompt, OPEN) {
            return;
        }
        sounds.write(PlaySound { name: "boot".into(), at: Some(body.at + Vec3::Y), volume: 0.5, pitch: 1.1 });
    } else {
        prompt.offer(RANK, SHUT);
        if pressed.takes(Action::Interact, &prompt, SHUT) {
            return;
        }
    }
    looking.bonnet = Some(car);
    open.write(bodywork::OpenPanel { car, slot: BONNET, seconds: 0.4 });
    let model = &fleet.models[built.model];
    let (new, plain) = (Damage::default(), Tune::default());
    let (damage, tune) = (damage.unwrap_or(&new), tuned.map_or(&plain, |t| &t.0));
    let figures = match looking.known {
        Some((c, version, f)) if (c, version) == (car, damage.version) => f,
        _ => measure(model, damage, tune),
    };
    looking.known = Some((car, damage.version, figures));
    // One that nobody of ours has driven yet has a full tank.
    let full = tank::of(&v.model).litres;
    let fuel = uses.0.then(|| tank.map_or((full, full), |t| (t.litres, t.full)));
    let mut text = engine(model, &figures, damage, tune, fuel);
    if let Some(Crooked(pull)) = crooked {
        // The first line of all: it is what the price does not say.
        text.insert_str(0, if *pull > 0.0 { "FRAME BENT, pulls to the left\n" } else { "FRAME BENT, pulls to the right\n" });
    }
    looking.card = Some((dealer::name_of(&v.model), text, ""));
}

fn scan(
    mut commands: Commands,
    mut looking: ResMut<Looking>,
    mut opened: MessageReader<AppOpened>,
    (clock, view, held): (Res<Clock>, Res<View>, Res<Held>),
    mut pressed: ResMut<Pressed>,
    (garaged, holdings): (Res<Garaged>, Res<Holdings>),
    player: Query<Hero, With<Player>>,
    cars: Query<CarSeen, Without<Player>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let Ok((me, body, act, seated, dead)) = player.single() else { return };
    let was = looking.scans;
    looking.scans |= opened.read().filter(|o| o.id == APP).count() > 0;
    if !looking.scans {
        return;
    }
    // The key that takes the phone out puts it away again.
    let away = was && pressed.focus == Focus::Game && (pressed.now(Action::Phone) || pressed.now(Action::Back));
    if away {
        pressed.just.retain(|a| !matches!(a, Action::Phone | Action::Back));
    }
    if away || seated || dead || held.aiming || *act == Act::Cuffed {
        (looking.scans, looking.aims) = (false, None);
        commands.entity(me).try_remove::<Pastime>();
        return;
    }
    if !was {
        commands.entity(me).try_insert(Pastime::Film { both: false });
    }
    let hit = |((car, b, v, ..), ..): &<CarSeen as bevy::ecs::query::QueryData>::Item<'_, '_>| {
        let to = b.at + Vec3::Y * b.half.y - view.eye;
        // The broad side of a near car covers more of the picture.
        let wide = (b.half.z * 0.7 / to.length().max(1.0)).clamp(0.06, 0.6);
        let off = view.forward.angle_between(to);
        (b.at.distance(body.at) < FAR && off < wide && !v.model.is_empty()).then_some((*car, off))
    };
    let best = cars.iter().filter_map(|c| hit(&c)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0);
    let time = match (best, looking.aims) {
        (Some(car), Some((last, t))) if car == last => t + clock.dt,
        _ => 0.0,
    };
    let before = looking.aims.map_or(0.0, |a| a.1);
    looking.aims = best.map(|car| (car, time));
    let hint = "{phone}: put it away";
    let Some(Ok(((_, b, v, ..), _, (parked, mine, guarded, _)))) = best.map(|car| cars.get(car)) else {
        looking.card = Some(("Car scanner".into(), "Look at a car near by.".into(), hint));
        return;
    };
    if time < TAKES {
        looking.card = Some(("Car scanner".into(), "Reading...".into(), hint));
        return;
    }
    if before < TAKES {
        sounds.write(PlaySound { name: "click".into(), at: Some(b.at), volume: 0.5, pitch: 1.4 });
    }
    let owned = oc_economy::plugin::papers(mine, &garaged);
    // What it fetches on a quiet day: stars come and go.
    let offer = oc_economy::plugin::offer(v, owned, holdings.0.fenced, &Wanted::default());
    let seen = Scanned { offer, parked: parked.copied(), guard: guarded.map(|g| g.0), driven: v.seats[0].is_some() };
    looking.card = Some((dealer::name_of(&v.model), security(&seen), hint));
}

fn show(looking: Res<Looking>, mut card: ResMut<GameCard>) {
    match &looking.card {
        Some((title, text, hint)) => {
            let ours = GameCard { title: title.clone(), text: text.clone(), hint: (*hint).into(), beside: true, ..default() };
            card.set_if_neq(ours);
        }
        None if card.beside && card.board.is_empty() => *card = GameCard::default(),
        None => {}
    }
}

fn row(mut phone: ResMut<PhoneApps>) {
    if !phone.0.iter().any(|a| a.id == APP) {
        let note = "What a car sells for, its locks and its alarm".into();
        phone.0.push(PhoneApp { id: APP.into(), name: "Car scanner".into(), note, ..default() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::car_file;
    use std::path::Path;

    fn model(id: &str) -> car::Model {
        car::Model::read(&car_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"), id, "json")).unwrap()
    }

    #[test]
    fn a_sports_car_is_faster_than_a_hatchback_and_wear_and_tuning_show() {
        let (hatch, sport) = (model("mote_hatch"), model("skarv_gt"));
        let (new, plain) = (Damage::default(), Tune::default());
        let (h, s) = (measure(&hatch, &new, &plain), measure(&sport, &new, &plain));
        println!("{h:?}\n{s:?}");
        assert!(s.top > h.top + 5.0 && s.hundred.unwrap() < h.hundred.unwrap() && s.horses > h.horses);
        for f in [h, s] {
            assert!((90.0..400.0).contains(&(f.top * KMH)) && (15.0..120.0).contains(&f.stops), "{f:?}");
        }
        let tuned = measure(&hatch, &new, &Tune { engine: 3, brakes: 3, ..plain.clone() });
        assert!(tuned.hundred.unwrap() < h.hundred.unwrap() && tuned.stops <= h.stops && tuned.horses > h.horses * 1.3);
        let worn = |engine: f32| {
            let mut d = Damage::default();
            d.engine = engine;
            d
        };
        let sick = measure(&hatch, &worn(0.6), &plain);
        assert!(sick.top < h.top && sick.horses < h.horses);
        let dead = measure(&hatch, &worn(1.0), &plain);
        assert_eq!((dead.top, dead.hundred), (0.0, None));

        let text = engine(&hatch, &h, &new, &plain, Some((20.0, 40.0)));
        assert!(text.starts_with("Top speed ") && text.contains("Fuel 20 of 40 l") && text.contains("Nothing tuned"), "{text}");
        // A line of the card has room for so much on a small picture.
        assert!(text.lines().all(|l| l.len() <= 34), "{text}");
    }

    #[test]
    fn the_scanner_tells_the_price_the_locks_and_the_alarm() {
        let offer = dealer::Offer { model: "mote_hatch", shape: 1.0, owned: false, police: false, wanted: false, today: 0 };
        let price = dealer::worth(&offer);
        let parked = Some(Parked { locked: true, alarmed: true, slot: 0 });
        let text = security(&Scanned { offer: offer.clone(), parked, guard: None, driven: false });
        assert!(text.starts_with(&format!("Sells for ${price}\nLocks: shut\nAlarm: FITTED\nNot yours")), "{text}");
        let text = security(&Scanned { offer: dealer::Offer { police: true, ..offer.clone() }, parked: None, guard: None, driven: true });
        assert!(text.starts_with("No sale: not touching a police car\nLocks: open, driver inside"), "{text}");
        let text = security(&Scanned { offer: dealer::Offer { owned: true, ..offer }, parked: None, guard: None, driven: false });
        assert!(text.contains("your key") && text.contains("with papers"), "{text}");
    }
}
