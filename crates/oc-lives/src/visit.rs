//! Residents on their way: the ones out walking near the player, handed to the street as visitors.
//!
//! A visitor appears where their walk is at that hour, walks the town's pavement to the door of where they go, and is let in there.
//! Nothing is stored: the same number at the same day and hour is the same walk every time.

use crate::{
    day::{Where, where_is},
    near::Near,
    people::{roll, salt},
    world::{Lives, Place},
};
use glam::Vec2;
use oc_people::{population::Visitor, streets::Streets};

/// The town the game's streets are: Port Wren, the first in the city data.
const GAME_TOWN: usize = 0;
/// How far from the player residents are looked for.
pub const RING: f32 = 95.0;

/// The residents' feed for the street: who is walking near the player at the city's day and hour.
pub struct Residents {
    pub lives: Lives,
    near: Near,
    /// The last question asked: where the player was, the day and the hour.
    pub last: Option<(Vec2, u32, f32)>,
}

impl Residents {
    pub fn new(lives: Lives) -> Residents {
        Residents { lives, near: Near::new(), last: None }
    }

    /// The residents who are out of doors near `centre` and not standing at a door: on their way.
    fn walking(&mut self, centre: Vec2, day: u32, hour: f32) -> Vec<(u32, Vec2, u32)> {
        let numbers = self.near.near_point(&self.lives, centre, RING, day, hour);
        numbers
            .into_iter()
            .filter_map(|n| match where_is(&self.lives, &self.lives.resident(n), day, hour) {
                Where::Walking { to, at, .. } => Some((n, at, to)),
                _ => None,
            })
            .collect()
    }
}

impl oc_people::population::Feed for Residents {
    fn visitors(&mut self, streets: &Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor> {
        self.last = Some((centre, day, hour));
        let mut out = Vec::new();
        for (number, at, to) in self.walking(centre, day, hour) {
            let dest = self.lives.place(to);
            if dest.town != GAME_TOWN {
                continue;
            }
            if let Some(route) = route(&self.lives, streets, at, dest) {
                let seed = roll(self.lives.town(to).seed, number, salt::LOOK);
                out.push(Visitor { number, seed, at, route });
            }
        }
        out
    }
}

/// The pavement links from where `at` is to the destination's pavement: the nearer way of the two that the link at `at` makes.
pub fn route(lives: &Lives, streets: &Streets, at: Vec2, dest: &Place) -> Option<Vec<u32>> {
    let town = lives.town(dest.id);
    let (id, _, _) = streets.nearest(at)?;
    let mut best: Option<(f32, Vec<u32>)> = None;
    for link in [id, id ^ 1] {
        let l = streets.link(link);
        let Some(rest) = town.links(l.to as usize, dest.node) else { continue };
        let cost = town.metres(l.to as usize, dest.node);
        if best.as_ref().is_none_or(|(c, _)| cost < *c) {
            let mut route = vec![link];
            route.extend(rest);
            best = Some((cost, route));
        }
    }
    best.map(|(_, route)| route)
}

/// The nearest resident out of doors within `radius` of `centre`, now.
pub fn nearest(feed: &mut Residents, centre: Vec2, radius: f32, day: u32, hour: f32) -> Option<u32> {
    let numbers = feed.near.near_point(&feed.lives, centre, radius, day, hour);
    numbers.into_iter().min_by(|a, b| {
        let at = |n: &u32| where_is(&feed.lives, &feed.lives.resident(*n), day, hour).at().distance(centre);
        at(a).total_cmp(&at(b))
    })
}

/// A line for the debug view: who the resident is, where they live and work, and where they are or are going.
pub fn describe(lives: &Lives, number: u32, day: u32, hour: f32) -> String {
    let r = lives.resident(number);
    let home = &lives.place(r.home).name;
    let job = match r.job {
        Some(j) => format!("{} ({:?}, {:?})", lives.place(j.place).name, lives.place(j.place).kind, j.shift),
        None => "none".to_string(),
    };
    let now = match where_is(lives, &r, day, hour) {
        Where::Inside { place, .. } => format!("inside {}", lives.place(place).name),
        Where::Outdoors { place, .. } => format!("outside {}", lives.place(place).name),
        Where::Walking { to, .. } => format!("walking to {}", lives.place(to).name),
    };
    format!("#{number} {} ({:?}, {}): home {home}; job {job}; now {now}", r.name, r.group, r.age)
}
