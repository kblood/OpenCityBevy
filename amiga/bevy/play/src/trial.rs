//! `--trial`: a hard three minutes for the bot. A minute by day where most stands, a minute there with the police behind him, a
//! minute at night with them still looking for him. He is healed all the time, so that the chase goes on.
//! After that it begins again. With `--at X,Z` all of it is there, so that two programs can be compared at one place.
//!
//! `--trial-long`: twenty minutes at the wheel, through the city. Nobody is after the bot and it is healed; where it does not get on
//! by itself it is set down in another street. A line for every minute.

use crate::{draw::Picture, progress::Progress};
use bevy::{measure::held, prelude::*};
use oc_contract::{Body, Clock, Health, Player, Teleport, Town, Vehicle, Wanted};
use oc_police::wants::SetStars;
use oc_sky::wants::SkyOrder;
use opencity_bevy::{bot::Bot, game::Game};
use std::collections::HashMap;

/// Its length in seconds.
pub const LONG: f32 = 180.0;
/// The same of the long one.
pub const TOUR: f32 = 1200.0;
const PARTS: [&str; 3] = ["the busiest place by day", "there with the police behind", "there at night"];

#[derive(Resource, Default)]
pub struct Trial {
    /// `--at`, if given: there instead of at the busiest place.
    place: Option<Vec2>,
    /// The police are after the player with so many stars.
    stars: u8,
    begun: Option<f64>,
    parts: usize,
    /// The next look at health and stars.
    next: f64,
}

impl Trial {
    pub fn at(place: Option<Vec2>, stars: u8) -> Trial {
        Trial { place, stars, ..default() }
    }
}

/// The middle of the 128 m of the city with the most walls and roofs within 200 m, in metres.
fn busiest(picture: &Picture) -> Vec2 {
    let mut cells: HashMap<[i32; 2], u32> = HashMap::new();
    for o in &picture.city.objects {
        let middle = [o.x0 / 2 + o.x1 / 2, o.z0 / 2 + o.z1 / 2].map(|v| v >> 23);
        *cells.entry(middle).or_default() += o.count as u32;
    }
    let sum = |[x, z]: [i32; 2]| (-1..=1).flat_map(|i| (-1..=1).map(move |j| [x + i, z + j])).filter_map(|c| cells.get(&c)).sum::<u32>();
    let best = cells.keys().copied().max_by_key(|&c| (sum(c), c)).unwrap_or_default();
    Vec2::from(best.map(|v| (v as f32 + 0.5) * 128.0))
}

pub fn lead(
    mut trial: ResMut<Trial>,
    (clock, picture, progress): (Res<Clock>, Res<Picture>, Res<Progress>),
    game: Option<Res<Game>>,
    wanted: Res<Wanted>,
    mut health: Query<&mut Health, With<Player>>,
    (mut teleport, mut stars, mut sky): (MessageWriter<Teleport>, MessageWriter<SetStars>, MessageWriter<SkyOrder>),
) {
    let Some(game) = game.filter(|g| g.ready) else { return };
    let since = clock.seconds - *trial.begun.get_or_insert(clock.seconds);
    let part = (trial.parts + PARTS.len() - 1) % PARTS.len();
    if since >= trial.parts as f64 * LONG as f64 / PARTS.len() as f64 {
        let part = trial.parts % PARTS.len();
        trial.parts += 1;
        let place = trial.place.unwrap_or_else(|| busiest(&picture));
        let (now, most) = held();
        progress.say(&format!("trial: {}, at {place}; {} KB held, {} at most", PARTS[part], now >> 10, most >> 10));
        if let Some((at, yaw)) = game.nearest_lane(place) {
            teleport.write(Teleport { who: game.at_wheel.unwrap_or(game.me), at: Vec3::new(at.x, 0.2, at.y), yaw });
        }
        sky.write(SkyOrder { hour: Some(if part == 2 { 23.0 } else { 13.0 }), weather: None, seconds: 0.0 });
    }
    if since < trial.next {
        return;
    }
    trial.next = since + 2.0;
    for mut h in &mut health {
        h.now = h.full;
    }
    if part == 1 && wanted.stars < trial.stars {
        stars.write(SetStars { stars: trial.stars });
    }
}

/// Within so many metres for so many seconds is no way through the city.
const STILL: (f32, f64) = (20.0, 45.0);

#[derive(Resource, Default)]
pub struct Tour {
    begun: Option<f64>,
    minutes: u32,
    /// The next look at health and stars.
    next: f64,
    /// Where he was when he last got on, and when.
    mark: (Vec2, f64),
    /// How often he was set down elsewhere.
    moved: u32,
    /// At the last line: the pictures, the metres at the wheel, and how often he had backed off.
    told: (usize, f32, u32),
}

pub fn tour(
    mut tour: ResMut<Tour>,
    (clock, picture, progress, mut bot): (Res<Clock>, Res<Picture>, Res<Progress>, ResMut<Bot>),
    game: Option<Res<Game>>,
    mut me: Query<(&Body, &mut Health), With<Player>>,
    (mut teleport, mut stars, wanted): (MessageWriter<Teleport>, MessageWriter<SetStars>, Res<Wanted>),
) {
    let Some(game) = game.filter(|g| g.ready) else { return };
    let Ok((body, mut health)) = me.single_mut() else { return };
    bot.tour = true;
    let since = clock.seconds - *tour.begun.get_or_insert(clock.seconds);
    let at = Vec2::new(body.at.x, body.at.z);
    if at.distance(tour.mark.0) > STILL.0 {
        tour.mark = (at, since);
    }
    if since - tour.mark.1 > STILL.1 {
        tour.moved += 1;
        let place = at + Vec2::from_angle(tour.moved as f32 * 2.4) * 300.0;
        if let Some((to, yaw)) = game.nearest_lane(place) {
            teleport.write(Teleport { who: game.at_wheel.unwrap_or(game.me), at: Vec3::new(to.x, 0.2, to.y), yaw });
        }
        tour.mark = (at, since);
    }
    if since >= tour.next {
        tour.next = since + 2.0;
        health.now = health.full;
        if wanted.stars > 0 {
            stars.write(SetStars { stars: 0 });
        }
    }
    if since >= (tour.minutes + 1) as f64 * 60.0 {
        tour.minutes += 1;
        let backed = bot.did.get("backed off").copied().unwrap_or(0);
        let (pictures, driven, freed) = tour.told;
        let new = picture.frames() - pictures;
        let ([each, slowest], (now, most)) = (picture.work(new), held());
        progress.say(&format!(
            "tour: minute {}, {new} pictures, {each:.0} ms of work each, {slowest:.0} the slowest; {:.1} MB held, {:.1} at most; at {:.0} {:.0}, {:.0} m driven, freed himself {} times, set down elsewhere {} so far",
            tour.minutes,
            now as f32 / 1048576.0,
            most as f32 / 1048576.0,
            at.x,
            at.y,
            bot.driven - driven,
            backed - freed,
            tour.moved
        ));
        tour.told = (picture.frames(), bot.driven, backed);
    }
}

/// `--car`: the player stands beside a free car on the longest straight road of the city, and nobody else drives. For trying the
/// handbrake and the like. Counts the player's jump there and then the car's.
#[derive(Resource, Default)]
pub struct Beside(u8, f64);

pub fn beside(
    mut done: ResMut<Beside>,
    (clock, progress, game): (Res<Clock>, Res<Progress>, Option<Res<Game>>),
    cars: Query<(Entity, &Body, &Vehicle)>,
    mut teleport: MessageWriter<Teleport>,
) {
    let Some(game) = game.filter(|g| g.ready) else { return };
    if done.0 > 1 || clock.seconds < done.1 + 1.0 {
        return;
    }
    let length = |r: &(Vec2, Vec2)| r.0.distance(r.1);
    let Some(&(a, b)) = game.places.parking.iter().max_by(|a, b| length(a).total_cmp(&length(b))) else { return };
    let along = (b - a).normalize();
    let Some((at, yaw)) = game.nearest_lane(a + along * 15.0) else { return };
    let ground = |p: Vec2| Vec3::new(p.x, 0.2, p.y);
    // On the left, where the wheel is.
    let door = at + opencity_bevy::car::left(yaw) * 2.0;
    if done.0 == 1 {
        let free = |c: &(Entity, &Body, &Vehicle)| c.2.seats.iter().all(Option::is_none) && c.1.half.x > 0.7;
        let far = |c: &(Entity, &Body, &Vehicle)| c.1.at.distance_squared(ground(at));
        let Some(car) = cars.iter().filter(free).min_by(|a, b| far(a).total_cmp(&far(b))) else { return };
        teleport.write(Teleport { who: car.0, at: ground(at), yaw });
        progress.say(&format!("beside a free {} at {at}, {:.0} m of road ahead", car.2.model, length(&(a, b)) - 15.0));
    }
    teleport.write(Teleport { who: game.me, at: ground(door), yaw });
    *done = Beside(done.0 + 1, clock.seconds);
}

/// `--from 88,30,88,44:5,10`: where the player stands, where he looks, and if wanted the day (Saturday is 5) and the hour at which
/// it begins, to see what is there only at times.
#[derive(Resource)]
pub struct From(pub Vec<f32>);

pub fn from(
    mut from: ResMut<From>,
    mut clock: ResMut<Clock>,
    (game, town): (Option<Res<Game>>, Option<Res<Town>>),
    mut teleport: MessageWriter<Teleport>,
) {
    let (Some(game), Some(town), &[x, z, to_x, to_z, ref when @ ..]) = (game, town, &from.0[..]) else { return };
    if clock.seconds < 0.5 {
        return;
    }
    if let &[day, hour] = when {
        (clock.day, clock.hour) = (day as u32, hour);
    }
    let at = Vec3::new(x, town.solids.ground(Vec2::new(x, z), 3.0, 0.2), z);
    teleport.write(Teleport { who: game.me, at, yaw: (to_x - x).atan2(to_z - z) });
    from.0.clear();
}
