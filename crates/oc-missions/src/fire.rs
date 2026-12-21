//! The fire service of the city: a burning car somebody rings about brings a truck that hoses it down and drives off again.

use glam::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    /// Somebody is ringing.
    Called,
    Responding,
    OnScene,
    Leaving,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    pub dt: f32,
    /// The burning car nearest to the player, if any, and the place it burns.
    pub burning: Option<Vec2>,
    /// The truck, once it is there, and its speed. `None` before that and when it is wrecked or taken by the player.
    pub truck: Option<(Vec2, f32)>,
    /// Nobody can see the truck, and it is far enough from the player to go.
    pub unseen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Bring the truck to this place.
    Send(Vec2),
    /// Water on the fire this frame.
    Water(Vec2),
    /// The work is over; the truck drives away.
    Leave,
    /// Take the truck away.
    Gone,
}

#[derive(Default)]
pub struct Response {
    pub stage: Stage,
    pub at: Vec2,
    spent: f32,
    stood: f32,
    out: f32,
    pause: f32,
}

const CALL: f32 = 5.0;
const THERE: f32 = 30.0;
const HOSE: f32 = 32.0;
const SAME: f32 = 40.0;
const LONGEST_DRIVE: f32 = 100.0;
const WATER_AFTER: f32 = 2.5;
const LONGEST_STAY: f32 = 45.0;
const PACK_UP: f32 = 5.0;
const PAUSE: f32 = 30.0;
const PAUSE_TAKEN: f32 = 90.0;
const LEAVE_LEAST: f32 = 4.0;
const LEAVE_MOST: f32 = 90.0;
/// How far off the truck comes in, and how it drives.
pub const ENTER: (f32, f32, f32) = (70.0, 280.0, 130.0);
pub const PACE: f32 = 1.25;

impl Response {
    pub fn step(&mut self, s: Sight) -> Option<Event> {
        self.pause = (self.pause - s.dt).max(0.0);
        self.spent += s.dt;
        let fire = s.burning.filter(|p| p.distance(self.at) < SAME);
        if self.stage != Stage::Idle && self.stage != Stage::Called && s.truck.is_none() && self.spent > 2.0 {
            // Stolen or wrecked: there is no second truck for a while.
            (self.stage, self.pause) = (Stage::Idle, PAUSE_TAKEN);
            return Some(Event::Gone);
        }
        match self.stage {
            Stage::Idle => {
                if let Some(at) = s.burning.filter(|_| self.pause == 0.0) {
                    self.at = at;
                    self.go(Stage::Called);
                }
            }
            Stage::Called if fire.is_none() => self.go(Stage::Idle),
            Stage::Called if self.spent > CALL => {
                self.go(Stage::Responding);
                return Some(Event::Send(self.at));
            }
            Stage::Called => {}
            Stage::Responding => {
                let there = s.truck.is_some_and(|(p, speed)| p.distance(self.at) < THERE && speed.abs() < 0.5);
                self.stood = if there { self.stood + s.dt } else { 0.0 };
                if self.stood > 0.8 {
                    self.go(Stage::OnScene);
                } else if self.spent > LONGEST_DRIVE || (fire.is_none() && self.spent > 20.0) {
                    return self.leave();
                }
            }
            Stage::OnScene => {
                self.out = if fire.is_none() { self.out + s.dt } else { 0.0 };
                if self.out > PACK_UP || self.spent > LONGEST_STAY {
                    return self.leave();
                }
                let near = s.truck.is_some_and(|(p, _)| p.distance(self.at) < HOSE);
                if let Some(at) = fire.filter(|_| near && self.spent > WATER_AFTER) {
                    return Some(Event::Water(at));
                }
            }
            Stage::Leaving => {
                if (s.unseen && self.spent > LEAVE_LEAST) || self.spent > LEAVE_MOST {
                    self.go(Stage::Idle);
                    self.pause = PAUSE;
                    return Some(Event::Gone);
                }
            }
        }
        None
    }

    fn leave(&mut self) -> Option<Event> {
        self.go(Stage::Leaving);
        Some(Event::Leave)
    }
    fn go(&mut self, stage: Stage) {
        (self.stage, self.spent, self.stood, self.out) = (stage, 0.0, 0.0, 0.0);
    }
}

/// The two-tone siren: the pitch at a time, high and low in turn.
pub fn siren(seconds: f64) -> f32 {
    if seconds.rem_euclid(1.3) < 0.65 { 0.82 } else { 0.62 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_truck_comes_hoses_and_leaves() {
        let mut fire = Response::default();
        let place = Vec2::new(50.0, 0.0);
        let mut s = Sight { dt: 0.1, burning: Some(place), ..Sight::default() };
        let mut run = |s: Sight, seconds: f32| (0..(seconds / s.dt) as usize).filter_map(|_| fire.step(s)).collect::<Vec<_>>();
        assert!(run(s, 4.5).is_empty(), "somebody has to ring first");
        assert_eq!(run(s, 1.0), [Event::Send(place)]);
        s.truck = Some((Vec2::new(150.0, 0.0), 12.0));
        assert!(run(s, 8.0).is_empty());
        s.truck = Some((Vec2::new(64.0, 0.0), 0.0));
        let water = run(s, 5.0);
        assert!(!water.is_empty() && water.iter().all(|e| *e == Event::Water(place)));
        s.burning = None;
        assert_eq!(run(s, 6.0), [Event::Leave]);
        s.unseen = true;
        assert_eq!(run(s, 5.0), [Event::Gone]);
        // Not straight back out for the next one.
        s.burning = Some(place);
        s.truck = None;
        assert!(run(s, 25.0).is_empty());
        assert_eq!(run(s, 9.5), [Event::Send(place)]);
        // Taken by the player on the way.
        assert_eq!(run(s, 3.0), [Event::Gone]);
    }
}
