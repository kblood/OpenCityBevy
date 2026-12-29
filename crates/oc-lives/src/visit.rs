//! Residents on their way: the ones out walking near the player, handed to the street as visitors.
//!
//! A visitor appears where their walk is at that hour, walks the town's pavement to the door of where they go, and goes in there.
//! A resident who has just come out of their door appears in the doorway and walks out of it. Nothing is stored: the same number at
//! the same day and hour is the same walk every time.

use crate::{
    day::{Where, where_is},
    near::Near,
    people::{roll, salt},
    world::{Lives, Place},
};
use glam::Vec2;
use oc_people::{population::Visitor, streets::Streets};
use std::collections::HashMap;

/// The town the game's streets are: Port Wren, the first in the city data.
pub const GAME_TOWN: usize = 0;
/// How far from the player residents are looked for.
pub const RING: f32 = 95.0;
/// Within this many metres of their door, a walker has only just come out of it.
const OUT: f32 = 2.5;
/// How many minutes ahead a frightened visitor is looked for on their way.
const AHEAD: u32 = 120;

/// The residents' feed for the street: who is walking near the player at the city's day and hour.
pub struct Residents {
    pub lives: Lives,
    /// The town whose streets this feed serves: its residents come in only on those.
    pub town: usize,
    near: Near,
    /// Each place's door in the city: the point outside it and the point inside. Places without one are not in it.
    pub doors: HashMap<u32, (Vec2, Vec2)>,
    /// The last question asked: where the player was, the day and the hour.
    pub last: Option<(Vec2, u32, f32)>,
}

impl Residents {
    /// The feed for the game's street, Port Wren.
    pub fn new(lives: Lives) -> Residents {
        Residents::for_town(lives, GAME_TOWN)
    }

    /// The feed for the streets of one town of the city data.
    pub fn for_town(lives: Lives, town: usize) -> Residents {
        Residents { lives, town, near: Near::new(), doors: HashMap::new(), last: None }
    }

    /// The residents out of doors near `centre`, not standing at a door: (number, where, walking from, walking to, metres along).
    fn walking(&mut self, centre: Vec2, day: u32, hour: f32) -> Vec<(u32, Vec2, u32, u32, f32)> {
        let numbers = self.near.near_point(&self.lives, centre, RING, day, hour);
        numbers
            .into_iter()
            .filter_map(|n| match where_is(&self.lives, &self.lives.resident(n), day, hour) {
                Where::Walking { from, to, at, along, .. } => Some((n, at, from, to, along)),
                _ => None,
            })
            .collect()
    }

    /// The visitor for a walker, if their walk is on the game's streets.
    fn visitor(&self, streets: &Streets, n: u32, at: Vec2, from: u32, to: u32, along: f32) -> Option<Visitor> {
        let dest = self.lives.place(to);
        if dest.town != self.town {
            return None;
        }
        let seed = roll(self.lives.seed, n, salt::LOOK);
        // Just out of their door: they start inside it, come out, and walk on from the pavement of the house.
        if let Some(&(_, inside)) = self.doors.get(&from) {
            let origin = self.lives.place(from);
            if along <= OUT && origin.town == self.town {
                let route = self.lives.town(from).links(origin.node, dest.node).filter(|r| !r.is_empty())?;
                return Some(Visitor { number: n, seed, at: inside, route, door: Some(self.doors[&from]), leaving: true });
            }
        }
        let route = route(&self.lives, streets, at, dest)?;
        Some(Visitor { number: n, seed, at, route, door: self.doors.get(&to).copied(), leaving: false })
    }
}

impl oc_people::population::Feed for Residents {
    fn visitors(&mut self, streets: &Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor> {
        self.last = Some((centre, day, hour));
        let walking = self.walking(centre, day, hour);
        walking.into_iter().filter_map(|(n, at, from, to, along)| self.visitor(streets, n, at, from, to, along)).collect()
    }

    fn way_on(&mut self, streets: &Streets, number: u32, at: Vec2, day: u32, hour: f32) -> Option<Visitor> {
        // Where their day takes them next: the walk they are on, or the first one that starts within the hour and a bit.
        let next = (0..=AHEAD).find_map(|k| {
            let h = hour + k as f32 / 60.0;
            match where_is(&self.lives, &self.lives.resident(number), day, h) {
                Where::Walking { to, .. } => Some(to),
                _ => None,
            }
        })?;
        let dest = self.lives.place(next);
        if dest.town != self.town {
            return None;
        }
        let route = route(&self.lives, streets, at, dest)?;
        let seed = roll(self.lives.seed, number, salt::LOOK);
        Some(Visitor { number, seed, at, route, door: self.doors.get(&next).copied(), leaving: false })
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

/// Where a resident is now (x, z in metres) and the door they are going to or are at, with what they are doing.
pub fn describe(lives: &Lives, number: u32, day: u32, hour: f32) -> String {
    let r = lives.resident(number);
    let home = &lives.place(r.home).name;
    let job = match r.job {
        Some(j) => format!("{} ({:?}, {:?})", lives.place(j.place).name, lives.place(j.place).kind, j.shift),
        None => "none".to_string(),
    };
    let w = where_is(lives, &r, day, hour);
    let at = w.at();
    let (goes, now) = match w {
        Where::Inside { place, .. } => (place, format!("inside {}", lives.place(place).name)),
        Where::Outdoors { place, .. } => (place, format!("outside {}", lives.place(place).name)),
        Where::Walking { to, .. } => (to, format!("walking to {}", lives.place(to).name)),
    };
    let door = lives.place(goes).door;
    format!(
        "#{number} {} ({:?}, {}): at x {:.1} z {:.1}, {now}, door x {:.1} z {:.1}; home {home}; job {job}",
        r.name, r.group, r.age, at.x, at.y, door.x, door.y
    )
}
