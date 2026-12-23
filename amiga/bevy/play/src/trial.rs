//! `--trial`: a hard three minutes for the bot. A minute by day where most stands, a minute there with the police behind him, a
//! minute at night with them still looking for him. He is healed all the time, so that the chase goes on.
//! After that it begins again.

use crate::{draw::Picture, progress::Progress};
use bevy::{measure::held, prelude::*};
use oc_contract::{Clock, Health, Player, Teleport, Wanted};
use oc_police::wants::SetStars;
use oc_sky::wants::SkyOrder;
use opencity_bevy::game::Game;
use std::collections::HashMap;

/// Its length in seconds.
pub const LONG: f32 = 180.0;
const PARTS: [&str; 3] = ["the busiest place by day", "there with the police behind", "there at night"];

#[derive(Resource, Default)]
pub struct Trial {
    begun: Option<f64>,
    parts: usize,
    /// The next look at health and stars.
    next: f64,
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
        let place = busiest(&picture);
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
    if part == 1 && wanted.stars < 3 {
        stars.write(SetStars { stars: 3 });
    }
}
