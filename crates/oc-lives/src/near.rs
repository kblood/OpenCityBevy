//! Who is out of doors near a place at an hour. Asked often, so it keeps the day's plans, and a grid of where everybody is at the
//! minute asked about. Exact in the end: a candidate from the grid is checked with [`where_is`](crate::day::where_is) at the hour.

use crate::{
    day::{Itinerary, locate, plan},
    people::Resident,
    world::Lives,
};
use glam::Vec2;
use std::collections::{BTreeMap, HashMap};

/// Grid cell size, metres.
const CELL: f32 = 50.0;
/// In a minute a walker goes this far: the grid is looked at this much wider than the radius.
const MINUTE: f32 = 1.3 * 60.0;

/// Where everybody out of doors is, at one minute of one day.
struct Grid {
    day: u32,
    minute: u32,
    cells: BTreeMap<(i32, i32), Vec<u32>>,
}

/// The day's plans, by number, and the grid of the last minute asked. Keep one of these for the whole game.
#[derive(Default)]
pub struct Near {
    plans: Option<(u32, Vec<(u32, Itinerary)>)>,
    grid: Option<Grid>,
    /// How many times the grid was rebuilt, for measuring.
    pub rebuilds: u32,
}

/// The hour a resident's own day is at, when the city's hour is `hour`: their day may have been moved by a shift.
pub fn hour_for(shifts: &HashMap<u32, f32>, n: u32, hour: f32) -> f32 {
    (hour - shifts.get(&n).copied().unwrap_or(0.0)).rem_euclid(24.0)
}

fn cell(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

impl Near {
    pub fn new() -> Near {
        Near::default()
    }

    /// The day's plans, by number, as they are before any shift.
    pub fn plans_for(&mut self, lives: &Lives, day: u32) -> &[(u32, Itinerary)] {
        if self.plans.as_ref().is_none_or(|(d, _)| *d != day) {
            let all: Vec<(u32, Itinerary)> = lives
                .residents()
                .map(|n| {
                    let r = lives.resident(n);
                    (n, plan(lives, &r, day))
                })
                .collect();
            self.plans = Some((day, all));
        }
        self.plans.as_ref().map_or(&[][..], |(_, p)| p.as_slice())
    }

    /// The residents out of doors within `radius` metres of the place's door at that day and hour, by number, with no shifts.
    pub fn near(&mut self, lives: &Lives, place: u32, radius: f32, day: u32, hour: f32) -> Vec<u32> {
        let door = lives.place(place).door;
        self.near_point(lives, &HashMap::new(), door, radius, day, hour)
    }

    /// Forget the grid, so the next question is asked of everybody again: a day has been shifted.
    pub fn forget(&mut self) {
        self.grid = None;
    }

    /// The residents out of doors within `radius` metres of `point` at that day and hour, by number. `shifts` moves a resident's day.
    pub fn near_point(&mut self, lives: &Lives, shifts: &HashMap<u32, f32>, point: Vec2, radius: f32, day: u32, hour: f32) -> Vec<u32> {
        let minute = (hour.rem_euclid(24.0) * 60.0).floor() as u32;
        let stale = self.grid.as_ref().is_none_or(|g| g.day != day || g.minute != minute);
        if stale {
            let plans = self.plans_for(lives, day).to_vec();
            let mut cells: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
            let at = minute as f32 / 60.0;
            for (n, it) in &plans {
                let w = locate(lives, it, hour_for(shifts, *n, at));
                if w.outdoors() {
                    cells.entry(cell(w.at())).or_default().push(*n);
                }
            }
            self.grid = Some(Grid { day, minute, cells });
            self.rebuilds += 1;
        }
        let reach = radius + MINUTE;
        let (lo, hi) = (cell(point - Vec2::splat(reach)), cell(point + Vec2::splat(reach)));
        let mut candidates: Vec<u32> = Vec::new();
        if let Some(grid) = &self.grid {
            for x in lo.0..=hi.0 {
                for z in lo.1..=hi.1 {
                    if let Some(list) = grid.cells.get(&(x, z)) {
                        candidates.extend(list.iter().copied());
                    }
                }
            }
        }
        // A resident whose day has been moved may be out now though the grid's minute had them indoors: they are always looked at.
        candidates.extend(shifts.keys().copied());
        candidates.sort_unstable();
        candidates.dedup();
        let plans = self.plans_for(lives, day);
        let mut out = Vec::new();
        for n in candidates {
            let Ok(i) = plans.binary_search_by_key(&n, |(m, _)| *m) else { continue };
            let w = locate(lives, &plans[i].1, hour_for(shifts, n, hour));
            if w.outdoors() && w.at().distance(point) <= radius {
                out.push(n);
            }
        }
        out
    }
}

/// The same question asked of every resident, with no index: what [`Near::near`] must agree with.
pub fn near_by_hand(lives: &Lives, place: u32, radius: f32, day: u32, hour: f32) -> Vec<u32> {
    let door = lives.place(place).door;
    lives
        .residents()
        .filter(|&n| {
            let r: Resident = lives.resident(n);
            let w = crate::day::where_is(lives, &r, day, hour);
            w.outdoors() && w.at().distance(door) <= radius
        })
        .collect()
}
