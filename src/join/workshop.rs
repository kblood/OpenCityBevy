//! The workshop: who gets in, what the player's own cars keep of it, and what the other systems hear of what is fitted.

use crate::{core::Between, game::Game};
use bevy::prelude::*;
use oc_air::wants::Look;
use oc_contract::*;
use oc_economy::{
    garage::{GARAGES, Garage, Place, find},
    plugin::{Garaged, Holdings, Mine},
    wants as money,
};
use oc_sky::wants::TyreSmoke;
use oc_sound::wants::OwnHorn;
use oc_vehicles::{
    damage::Damage,
    facts::{self, Use},
};
use oc_workshop::{
    book::{Book, KEY},
    plugin::FIRST_LOOK,
    tune::{Kind, Slot, Subject, Tune},
    wants::{Enter, Showroom, Trying, Tuned},
};

/// Like the counters: below what a mission asks for.
const RANK: u8 = 5;
const DOOR: &str = "E  WORKSHOP";
const ADVICE: &str = "Stop your car on the drive of your garage to work on it";
/// How far in front of a garage door its workshop is, and how far beside the walls.
const DRIVE: f32 = 9.0;
const BESIDE: f32 = 1.0;
/// Taller than this is a lorry.
const TALL: f32 = 2.4;
/// How long a horn sounds that is looked at.
const TOOT: f32 = 0.6;

pub struct WorkshopJoin;
impl Plugin for WorkshopJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Books>()
            .add_systems(Update, (from_the_bay, plate).in_set(Between::Begin))
            .add_systems(Update, (on_the_drive.run_if(resource_exists::<Game>), camera).in_set(Between::Answer))
            .add_systems(Update, (books, extras).chain().in_set(Phase::React));
    }
}

/// What the workshop has to know about a model, or why it does not touch it.
fn subject(model: &str) -> Result<Subject, &'static str> {
    let f = facts::of(model);
    let kind = match f.used_for {
        Use::Police | Use::Ambulance | Use::Fire | Use::Army => return Err("The mechanics do not touch the city's vehicles"),
        _ if model.starts_with("tallow_") => return Err("There is nothing to tune on a bicycle"),
        Use::Bike => Kind::Bike,
        _ if f.size.y > TALL => Kind::Lorry,
        _ => Kind::Car,
    };
    Ok(Subject {
        kind,
        convertible: f.id == "marlow_cabrio",
        livery: f.used_for == Use::Taxi,
        winged: f.id == "sirel_sport",
        sides: super::firms::board(f.id).is_some(),
    })
}

/// "Tuning" was chosen at the respray shop.
fn from_the_bay(
    mut asked: MessageReader<money::Workshop>,
    cars: Query<(&Vehicle, Has<Mine>)>,
    mut enter: MessageWriter<Enter>,
    mut notice: MessageWriter<Notice>,
) {
    for a in asked.read() {
        let Ok((vehicle, his)) = cars.get(a.car) else { continue };
        match subject(&vehicle.model) {
            Ok(subject) => _ = enter.write(Enter { car: a.car, place: a.place.into(), subject, his }),
            Err(why) => _ = notice.write(Notice { text: why.into(), big: false, answer: true }),
        }
    }
}

/// Three letters and three numbers, the same for the same car. Letters that look like numbers are not used.
fn plate_of(id: u32) -> String {
    const LETTERS: &[u8] = b"BCDFGHJKLMNPRSTVWXZ";
    let mut n = id.wrapping_mul(2_654_435_761) >> 4;
    let mut next = |of: u32| {
        let i = n % of;
        n /= of;
        i
    };
    let number = next(900) + 100;
    let letters: String = (0..3).map(|_| LETTERS[next(LETTERS.len() as u32) as usize] as char).collect();
    format!("{letters} {number}")
}

/// A car with new papers has a plate that goes with them, unless he chose its letters himself.
fn plate(mut commands: Commands, mut asked: MessageReader<money::Registered>, cars: Query<(&Mine, Option<&Tuned>)>) {
    for a in asked.read() {
        let Ok((mine, tuned)) = cars.get(a.0) else { continue };
        let mut tune = tuned.map_or_else(Tune::default, |t| t.0.clone());
        if tune.plate.is_empty() {
            tune.plate = plate_of(mine.0);
            commands.entity(a.0).try_insert(Tuned(tune));
        }
    }
}

/// On the drive before the door; further in the walls are in the way of the lift.
fn on_drive(g: &Garage, at: Vec2) -> bool {
    let l = g.local(at);
    l.x.abs() < g.width() / 2.0 + BESIDE && (-DRIVE..0.0).contains(&l.y)
}

/// The player's garages have a workshop on the drive, for his own cars.
fn on_the_drive(
    holdings: Res<Holdings>,
    (menu, pressed, wanted): (Res<Menu>, Res<Pressed>, Res<Wanted>),
    mut prompt: ResMut<Prompt>,
    player: Query<&Seated, (With<Player>, Without<Dead>)>,
    cars: Query<(&Body, &Vehicle), With<Mine>>,
    mut enter: MessageWriter<Enter>,
) {
    let Some(seat) = player.single().ok().filter(|s| s.seat == 0) else { return };
    let Ok((body, vehicle)) = cars.get(seat.car) else { return };
    if body.velocity.length_squared() > 1.0 || !menu.owner.is_empty() || pressed.focus != Focus::Game || wanted.stars > 0 {
        return;
    }
    let at = Vec2::new(body.at.x, body.at.z);
    let Some(g) = GARAGES.iter().find(|g| (g.within(at) || on_drive(g, at)) && holdings.0.opens(g)) else { return };
    if g.within(at) {
        return prompt.offer(RANK, "WORKSHOP · Roll out onto the drive");
    }
    let Ok(subject) = subject(&vehicle.model) else { return };
    prompt.offer(RANK, DOOR);
    if prompt.read(DOOR) && pressed.now(Action::Interact) {
        enter.write(Enter { car: seat.car, place: g.name.into(), subject, his: true });
    }
}

/// Over the counter of a gun shop, onto the weapon that lies there, to the right of the list.
fn at_the_counter(on: &money::OnCounter) -> Look {
    const BACK: f32 = 1.15;
    // The counter runs across the way the customer looks.
    let yaw = on.yaw - std::f32::consts::FRAC_PI_2;
    let right = Vec3::new(-yaw.cos(), 0.0, yaw.sin());
    Look { anchor: on.at - right * BACK * 0.36, yaw, pitch: 0.85, back: BACK, fov: 54.0, roll: 0.0 }
}

/// The camera goes round the car on the lift, which stands to the right of the list.
fn camera(
    (show, counter): (Res<Showroom>, Res<money::Looked>),
    town: Option<Res<Town>>,
    game: Option<ResMut<Game>>,
    cars: Query<(&Body, Option<&Trying>)>,
) {
    let (Some(mut game), Some(town)) = (game, town) else { return };
    let look = show.0.and_then(|(car, turn)| {
        let (body, trying) = cars.get(car).ok()?;
        let far = body.half.z * 1.1 + 3.4;
        if trying.is_some_and(|t| t.slot == Some(Slot::Interior)) {
            // From between the rear seats, a little to the right, onto those in front.
            let turned = Quat::from_rotation_y(body.yaw);
            let anchor = body.at + turned * Vec3::new(-0.1, 0.42, -0.1);
            return Some(Look { anchor, yaw: body.yaw + (turn - FIRST_LOOK) * 0.5, pitch: 0.42, back: 0.75, fov: 70.0, roll: 0.0 });
        }
        let (turn, pitch, back) = match trying.and_then(|t| t.slot) {
            // The plate from straight behind, wheels from the side, the colours from above.
            Some(Slot::Plate) => (turn - FIRST_LOOK, 0.16, body.half.z + 2.3),
            Some(Slot::Wheels | Slot::Suspension | Slot::Skirts) => (turn + 0.7, 0.1, far - 1.0),
            // The pipes low from behind, the bonnet and the nose from in front.
            Some(Slot::Exhaust) => (turn - 0.1, 0.1, body.half.z + 2.6),
            Some(Slot::Bonnet) => (turn + 2.2, 0.4, far - 1.0),
            Some(Slot::Bumpers) => (turn + 2.0, 0.12, far - 0.6),
            Some(Slot::Glow) => (turn, 0.14, far),
            Some(Slot::Paint | Slot::Second | Slot::Pattern) => (turn, 0.34, far),
            _ => (turn, 0.22, far),
        };
        let yaw = body.yaw + turn;
        let right = Vec3::new(-yaw.cos(), 0.0, yaw.sin());
        // Beside the car, but not in a wall where the drive is narrow.
        let middle = body.at + Vec3::Y * 0.75;
        let anchor = middle - right * town.solids.sweep(middle, -right, back * 0.19, 0.28);
        Some(Look { anchor, yaw, pitch, back, fov: 54.0, roll: 0.0 })
    });
    let look = look.or_else(|| counter.0.as_ref().map(at_the_counter));
    if game.turntable != look {
        game.turntable = look;
    }
}

/// What is fitted to the player's own cars. A car that is far away has no body, but its line stays.
#[derive(Resource, Default)]
pub(super) struct Books {
    book: Book,
    /// His cars of the frame before.
    known: Vec<u32>,
    /// He was told about the drives.
    told: bool,
}

/// Keeps the book and the cars in step, and the book in the save.
pub(super) fn books(
    mut commands: Commands,
    mut books: ResMut<Books>,
    garaged: Option<Res<Garaged>>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    changed: Query<(&Mine, &Tuned), Changed<Tuned>>,
    bare: Query<(Entity, &Mine), Without<Tuned>>,
    strange: Query<(&Body, &Vehicle, &Tuned), Without<Mine>>,
    mut notice: MessageWriter<Notice>,
) {
    let Some(garaged) = garaged else { return };
    let Books { book, known, told } = &mut *books;
    let loaded = restored.read().count() > 0;
    if loaded {
        *book = Book::read(parts.0.get(KEY));
    } else {
        for (mine, tuned) in &changed {
            book.note(mine.0, &tuned.0);
        }
    }
    let cars = &garaged.fleet.cars;
    if loaded || !cars.iter().map(|c| c.id).eq(known.iter().copied()) {
        for car in cars.iter().filter(|c| !loaded && !known.contains(&c.id)) {
            // A car he just put away gets a number; what he had fitted to it before stays on it.
            let Place::Garage { id, .. } = &car.place else { continue };
            let Some(g) = find(id) else { continue };
            let here = |b: &Body| g.within(Vec2::new(b.at.x, b.at.z));
            if let Some((_, _, tuned)) = strange.iter().find(|(b, v, _)| v.model == car.model && here(b)) {
                book.note(car.id, &tuned.0);
            }
        }
        book.keep(|id| cars.iter().any(|c| c.id == id));
        known.clear();
        known.extend(cars.iter().map(|c| c.id));
    }
    // A car from the dealer has its number before it ever comes to a garage.
    if !*told && cars.iter().any(|c| matches!(c.place, Place::Garage { .. })) {
        *told = true;
        if !loaded {
            notice.write(Notice { text: ADVICE.into(), big: false, answer: false });
        }
    }
    for (car, mine) in &bare {
        if let Some(tune) = book.0.get(&mine.0) {
            commands.entity(car).try_insert(Tuned(tune.clone()));
        }
    }
    if saving.read().count() > 0 {
        parts.0.insert(KEY.into(), book.write());
    }
}

type Fitted = (
    Entity,
    Option<&'static Tuned>,
    Option<&'static Trying>,
    Option<&'static OwnHorn>,
    Option<&'static TyreSmoke>,
    Option<&'static mut Damage>,
);
type Touched = Or<(With<Tuned>, With<Trying>, With<OwnHorn>, With<TyreSmoke>)>;

/// Plates against damage, the horn and the colour of the smoke.
fn extras(
    mut commands: Commands,
    clock: Res<Clock>,
    mut cars: Query<Fitted, Touched>,
    // The horn that is looked at, and how long it still sounds.
    mut toot: Local<(u8, f32)>,
) {
    let mut listening = false;
    for (car, tuned, trying, horn, smoke, damage) in &mut cars {
        // Only what is paid for protects.
        let plating = tuned.map_or(1.0, |t| t.0.plating());
        if let Some(mut damage) = damage
            && damage.plating != plating
        {
            damage.plating = plating;
        }
        let standard = Tune::default();
        let tune = trying.map(|t| &t.tune).or(tuned.map(|t| &t.0)).unwrap_or(&standard);
        let tries = |slot: Slot| trying.is_some_and(|t| t.slot == Some(slot));
        if tries(Slot::Horn) {
            listening = true;
            if toot.0 != tune.horn {
                *toot = (tune.horn, TOOT);
            }
            toot.1 -= clock.dt;
        }
        let sounding = tries(Slot::Horn) && toot.1 > 0.0;
        let own = tune.horn_sound().map(|(sound, pitch, volume)| OwnHorn { sound, pitch, volume, sounding });
        if own.as_ref() != horn {
            match own {
                Some(own) => _ = commands.entity(car).try_insert(own),
                None => _ = commands.entity(car).try_remove::<OwnHorn>(),
            }
        }
        let own = tune.smoke_colour().map(|colour| TyreSmoke { colour, shown: tries(Slot::Smoke) });
        if own.as_ref() != smoke {
            match own {
                Some(own) => _ = commands.entity(car).try_insert(own),
                None => _ = commands.entity(car).try_remove::<TyreSmoke>(),
            }
        }
    }
    if !listening {
        *toot = (0, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drive_is_before_the_door_and_not_in_the_house() {
        for g in &GARAGES {
            assert!(on_drive(g, g.point(0.0, -4.0)) && !g.within(g.point(0.0, -4.0)), "{}", g.id);
            assert!(!on_drive(g, g.point(0.0, 3.0)) && !on_drive(g, g.point(0.0, -12.0)), "{}", g.id);
            assert!(!on_drive(g, g.point(g.width() / 2.0 + 1.5, -4.0)), "{}", g.id);
        }
    }

    #[test]
    fn the_first_car_in_a_garage_brings_the_advice_also_when_it_was_bought() {
        let mut app = App::new();
        app.init_resource::<Books>().init_resource::<Garaged>().init_resource::<SaveParts>();
        app.add_message::<Saving>().add_message::<Restored>().add_message::<Notice>().add_systems(Update, books);
        let mut advised = move |change: &dyn Fn(&mut Garaged)| {
            change(&mut app.world_mut().resource_mut::<Garaged>());
            app.update();
            app.world_mut().resource_mut::<Messages<Notice>>().drain().filter(|n| n.text == ADVICE).count()
        };
        let kept = |bay| Place::Garage { id: "cinder-row".into(), bay };
        let bought = |g: &mut Garaged| {
            g.fleet.cars.clear();
            g.fleet.add("brannock_muscle", 0, 1.0, Place::Street { at: Vec3::ZERO, yaw: 0.0 });
        };
        assert_eq!(advised(&bought), 0, "it stands in the dealer's yard");
        assert_eq!(advised(&|g| g.fleet.cars[0].place = kept(0)), 1);
        assert_eq!(advised(&|_| ()), 0);
        assert_eq!(advised(&|g| _ = g.fleet.add("mote_hatch", 0, 1.0, kept(1))), 0, "once is enough");
    }

    #[test]
    fn every_model_is_taken_or_refused_for_a_reason() {
        for m in facts::MODELS.iter() {
            let service = matches!(m.used_for, Use::Police | Use::Ambulance | Use::Fire | Use::Army);
            let refused = service || m.id.starts_with("tallow_");
            assert_eq!(subject(m.id).is_err(), refused, "{}", m.id);
        }
        assert_eq!(subject("sirel_sport").map(|s| s.winged), Ok(true), "it has a wing already");
        assert!(facts::MODELS.iter().filter_map(|m| subject(m.id).ok()).any(|s| s.livery), "the taxi keeps its colour");
        assert!(facts::MODELS.iter().filter_map(|m| subject(m.id).ok()).any(|s| s.kind == Kind::Lorry));
    }
}
