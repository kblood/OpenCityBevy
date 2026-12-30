//! The player's own cars: on the street, in a lock-up, or towed away to the lot.

use crate::{
    dialog::Row,
    estate::HALL,
    places::{Bay, flat, heading},
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub const FEE: i64 = 150;
pub const BAY_WIDTH: f32 = 3.9;
pub const DEPTH: f32 = 7.2;
pub const WALL: f32 = 0.22;
/// A car whose middle is this far in has been driven in.
const INSIDE: f32 = 2.0;
/// Tow lot: the marked place where a fetched car stands.
pub const TOW_SPOT: Bay = Bay::new(265.72, 150.24, 1.7, 3.1, PI);

#[derive(Clone, Copy, Debug)]
pub struct Garage {
    pub id: &'static str,
    pub name: &'static str,
    /// The middle of the front, on the ground.
    pub door: Vec2,
    /// Inwards.
    pub yaw: f32,
    pub bays: u8,
    /// It opens for whoever has bought the home with the same id.
    pub with_home: bool,
    /// The city has built this one: only a shutter of this width and height is ours.
    pub front: Option<Vec2>,
}
const OURS: Garage = Garage { id: "", name: "", door: Vec2::ZERO, yaw: 0.0, bays: 1, with_home: false, front: None };
pub const GARAGES: [Garage; 9] = [
    Garage { id: "seagrape-1", name: "Seagrape Lock-ups", door: Vec2::new(266.2, 262.4), yaw: 0.0, bays: 2, ..OURS },
    Garage { id: "seagrape-2", name: "Seagrape End", door: Vec2::new(247.2, 262.4), yaw: 0.0, bays: 1, ..OURS },
    Garage { id: "cinder-row", name: "Cinder Row Garage", door: Vec2::new(279.0, 243.2), yaw: PI, bays: 1, ..OURS },
    Garage { id: "room-6", name: "Motel Garage", door: Vec2::new(-121.0, -167.0), yaw: PI, bays: 1, with_home: true, ..OURS },
    Garage {
        id: "wren-flat",
        name: "Wren Flat Garage",
        door: Vec2::new(231.12, 15.8),
        yaw: 0.0,
        bays: 1,
        with_home: true,
        front: Some(Vec2::new(5.4, 2.5)),
    },
    Garage { id: "alder", name: "Alder Garage", door: Vec2::new(378.0, 146.0), yaw: 0.0, bays: 2, with_home: true, ..OURS },
    Garage { id: "alderbank", name: "Alderbank Garage", door: Vec2::new(262.0, -254.0), yaw: -PI / 2.0, bays: 2, with_home: true, ..OURS },
    Garage { id: "heron-house", name: "Heron Garage", door: Vec2::new(316.0, -622.0), yaw: PI, bays: 4, with_home: true, ..OURS },
    Garage { id: HALL, name: "Tidewater Hall", door: Vec2::new(275.0, 227.0), yaw: PI, bays: 6, with_home: true, ..OURS },
];
pub fn find(id: &str) -> Option<&'static Garage> {
    GARAGES.iter().find(|g| g.id == id)
}

impl Garage {
    pub fn width(&self) -> f32 {
        self.front.map_or(self.bays as f32 * BAY_WIDTH, |f| f.x) + 2.0 * WALL
    }
    /// Across and inwards from the middle of the front.
    pub fn local(&self, p: Vec2) -> Vec2 {
        Bay { at: self.door, half: Vec2::ONE, yaw: self.yaw }.local(p)
    }
    pub fn point(&self, across: f32, inwards: f32) -> Vec2 {
        let f = heading(self.yaw);
        self.door + Vec2::new(f.y, -f.x) * across + f * inwards
    }
    /// The middle of a parking bay across the front.
    pub fn bay_across(&self, bay: u8) -> f32 {
        (bay as f32 + 0.5 - self.bays as f32 / 2.0) * BAY_WIDTH
    }
    /// A stored car stands nose out, ready to leave.
    pub fn stored(&self, bay: u8) -> (Vec2, f32) {
        (self.point(self.bay_across(bay), DEPTH / 2.0 + 0.15), self.yaw + PI)
    }
    pub fn driven_in(&self, p: Vec2) -> bool {
        let l = self.local(p);
        l.x.abs() < self.width() / 2.0 && (INSIDE..DEPTH).contains(&l.y)
    }
    pub fn within(&self, p: Vec2) -> bool {
        let l = self.local(p);
        l.x.abs() < self.width() / 2.0 && (0.0..DEPTH).contains(&l.y)
    }
    /// A car here would be hit by the shutter.
    pub fn in_doorway(&self, p: Vec2) -> bool {
        let l = self.local(p);
        l.x.abs() < self.width() / 2.0 + 0.5 && l.y.abs() < 2.8
    }
}

/// The roller door: opens for the player and shuts behind him.
#[derive(Clone, Copy, Debug, Default)]
pub struct Door {
    /// 0 shut, 1 open.
    pub open: f32,
    wants: bool,
    /// Shut behind him after he has left a car there: stays shut until he goes away or comes right up to it.
    held: bool,
}
impl Door {
    const OPENS: f32 = 9.0;
    const CLOSES: f32 = 13.0;
    const RIGHT_UP: f32 = 2.5;
    const SPEED: f32 = 0.8;

    pub fn hold_shut(&mut self) {
        (self.wants, self.held) = (false, true);
    }
    /// True when it moved.
    pub fn tick(&mut self, distance: f32, blocked: bool, dt: f32) -> bool {
        self.held &= distance > Self::RIGHT_UP && distance < Self::CLOSES;
        if distance > Self::CLOSES {
            self.wants = false;
        } else if distance < Self::OPENS && !self.held {
            self.wants = true;
        }
        let target = if self.wants { 1.0 } else { 0.0 };
        if target < self.open && blocked {
            return false;
        }
        let before = self.open;
        self.open += (target - self.open).clamp(-Self::SPEED * dt, Self::SPEED * dt);
        self.open != before
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Street { at: Vec3, yaw: f32 },
    Garage { id: String, bay: u8 },
    Towed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnedCar {
    pub id: u32,
    pub model: String,
    pub paint: u32,
    /// 1 new, 0 wrecked.
    pub shape: f32,
    pub place: Place,
    /// It was somebody else's: kept here, but the dealer sees that it has no papers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stolen: bool,
    /// A workshop gave it papers and a plate since. It is his like any other, but the dealer knows such papers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub registered: bool,
    /// Its frame is bent, see [`Bent`](crate::wants::Bent).
    #[serde(default, skip_serializing_if = "is_straight")]
    pub bent: f32,
}
fn is_straight(bent: &f32) -> bool {
    *bent == 0.0
}
impl OwnedCar {
    /// His own: bought, or registered since.
    pub fn yours(&self) -> bool {
        !self.stolen || self.registered
    }
    /// Where its body stands, if it has one.
    pub fn stands(&self) -> Option<(Vec2, f32)> {
        match &self.place {
            Place::Street { at, yaw } => Some((flat(*at), *yaw)),
            Place::Garage { id, bay } => find(id).map(|g| g.stored(*bay)),
            Place::Towed => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Fleet {
    pub cars: Vec<OwnedCar>,
}

/// What the garage man sees in the car that has just been driven in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arriving {
    /// Its id, if it is his already.
    pub id: Option<u32>,
    pub police: bool,
    /// It has fewer or more than four wheels.
    pub no_car: bool,
    pub shape: f32,
    pub wanted: bool,
}

impl Fleet {
    pub fn add(&mut self, model: &str, paint: u32, shape: f32, place: Place) -> u32 {
        let id = 1 + self.cars.iter().map(|c| c.id).max().unwrap_or(0);
        self.cars.push(OwnedCar { id, model: model.into(), paint, shape, place, stolen: false, registered: false, bent: 0.0 });
        id
    }
    pub fn get(&self, id: u32) -> Option<&OwnedCar> {
        self.cars.iter().find(|c| c.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut OwnedCar> {
        self.cars.iter_mut().find(|c| c.id == id)
    }
    pub fn remove(&mut self, id: u32) -> Option<OwnedCar> {
        let i = self.cars.iter().position(|c| c.id == id)?;
        Some(self.cars.remove(i))
    }
    fn holder(&self, garage: &str, bay: u8) -> Option<u32> {
        self.cars.iter().find(|c| matches!(&c.place, Place::Garage { id, bay: b } if id == garage && *b == bay)).map(|c| c.id)
    }
    /// The free bay nearest to `across` (metres from the middle of the front). A bay held by `mine` counts as free.
    pub fn free_bay(&self, garage: &Garage, across: f32, mine: Option<u32>) -> Option<u8> {
        let free = |&bay: &u8| self.holder(garage.id, bay).is_none_or(|id| Some(id) == mine);
        let gap = |bay: u8| (garage.bay_across(bay) - across).abs();
        (0..garage.bays).filter(free).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
    }

    /// Why this car cannot be kept here.
    pub fn refusal(&self, garage: &Garage, car: &Arriving) -> Option<&'static str> {
        if car.police {
            Some("They'd find it here")
        } else if car.no_car {
            Some("Cars only")
        } else if car.shape <= 0.0 {
            Some("Too wrecked to keep")
        } else if car.wanted {
            Some("Lose the police first")
        } else {
            self.free_bay(garage, 0.0, car.id).is_none().then_some("This garage is full")
        }
    }

    /// Puts a loaded list in order: ids once each, and no two cars in one bay. Nothing is thrown away.
    pub fn tidy(cars: Vec<OwnedCar>) -> Fleet {
        let mut fleet = Fleet::default();
        for mut car in cars {
            if car.id == 0 || fleet.get(car.id).is_some() {
                car.id = 1 + fleet.cars.iter().map(|c| c.id).max().unwrap_or(0);
            }
            if let Place::Garage { id, bay } = &car.place {
                car.place = match find(id) {
                    Some(g) if *bay < g.bays && fleet.holder(id, *bay).is_none() => car.place,
                    Some(g) => fleet.free_bay(g, 0.0, None).map_or(Place::Towed, |bay| Place::Garage { id: id.clone(), bay }),
                    None => Place::Towed,
                };
            }
            fleet.cars.push(car);
        }
        fleet
    }
}

/// The tow lot's list. A fetched car goes to the first free bay of a garage that opens for him, or stands on the lot.
pub fn tow_rows(fleet: &Fleet, spot_free: bool, opens: impl Fn(&Garage) -> bool, name: impl Fn(&str) -> String) -> Vec<Row> {
    let mut rows = Vec::new();
    for car in fleet.cars.iter().filter(|c| c.place == Place::Towed) {
        let name = name(&car.model);
        let here = (!spot_free).then_some("A car stands on the lot");
        rows.push(Row::new(format!("here/{}", car.id), format!("{name}, here"), FEE).note("Pick it up outside").refused(here));
        let to = GARAGES.iter().find(|g| opens(g) && fleet.free_bay(g, 0.0, None).is_some());
        let label = to.map_or(format!("{name}, to a garage"), |g| format!("{name}, to {}", g.name));
        let full = to.is_none().then_some("No free garage bay");
        rows.push(Row::new(format!("garage/{}", car.id), label, FEE).note("Delivered at once").refused(full));
    }
    if rows.is_empty() {
        rows.push(Row::new("none", "Nothing of yours here", 0).refused(Some("Nothing of yours here")));
    }
    rows
}

/// True when a car was left where it cannot stand: on a built plot (`held`), or on the asphalt away from any kerbside parking.
/// `roads` are low and high corners, `kerbs` the middle lines of the parking runs; a run whose middle is on a built plot is no
/// kerbside parking any more.
pub fn left_in_lane(
    at: Vec2,
    roads: impl IntoIterator<Item = (Vec2, Vec2)>,
    kerbs: impl IntoIterator<Item = (Vec2, Vec2)>,
    held: impl Fn(Vec2) -> bool,
) -> bool {
    if held(at) {
        return true;
    }
    let on_road = roads.into_iter().any(|(low, high)| at.cmpge(low).all() && at.cmple(high).all());
    let kerbs = kerbs.into_iter().filter(|&(a, b)| !held((a + b) * 0.5));
    on_road
        && !kerbs.into_iter().any(|(a, b)| {
            let along = b - a;
            let s = ((at - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + along * s).distance(at) < 1.7
        })
}

#[cfg(test)]
mod lane_tests {
    use super::*;

    /// A road from x 0 to 100, z 0 to 10, and a kerb run beside it at z 12 from x 40 to 60.
    fn road() -> Vec<(Vec2, Vec2)> {
        vec![(Vec2::ZERO, Vec2::new(100.0, 10.0))]
    }
    fn kerb() -> Vec<(Vec2, Vec2)> {
        vec![(Vec2::new(40.0, 12.0), Vec2::new(60.0, 12.0))]
    }
    fn nothing_held(_: Vec2) -> bool {
        false
    }

    #[test]
    fn a_car_on_the_asphalt_is_left_in_a_lane_and_one_at_a_kerb_is_not() {
        assert!(left_in_lane(Vec2::new(20.0, 5.0), road(), kerb(), nothing_held), "on the road, no kerb there");
        assert!(!left_in_lane(Vec2::new(50.0, 12.0), road(), kerb(), nothing_held), "at a kerb");
    }

    #[test]
    fn a_car_on_a_built_plot_is_towed_even_off_the_road() {
        let plot = |p: Vec2| (20.0..=30.0).contains(&p.x) && (40.0..=50.0).contains(&p.y);
        assert!(left_in_lane(Vec2::new(25.0, 45.0), road(), kerb(), plot), "off the road, on held ground");
        assert!(!left_in_lane(Vec2::new(25.0, 45.0), road(), kerb(), nothing_held), "and nothing is held: no tow");
    }

    #[test]
    fn a_kerb_on_a_built_plot_is_no_kerbside_parking_any_more() {
        // The car is at its own run, which is on held ground: towed, although the kerb is the same as before.
        let held = |p: Vec2| (35.0..=65.0).contains(&p.x) && (0.0..=20.0).contains(&p.y);
        assert!(left_in_lane(Vec2::new(50.0, 12.0), road(), kerb(), held));
    }
}
