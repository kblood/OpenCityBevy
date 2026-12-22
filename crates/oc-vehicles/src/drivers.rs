//! How people in cars answer a gun or a ram: some raise their hands, some leave the car and run, some step on it; a driver
//! who was rammed hoots and shakes a fist, or drives off.

use crate::chance;

/// A gun points at somebody this near and this close to the line of fire.
pub const AIM_REACH: f32 = 32.0;
pub const AIM_WIDTH: f32 = 1.5;
/// Shots are frightening within this.
pub const SHOT_REACH: f32 = 14.0;
/// A ram harder than this gets an answer, m/s.
pub const RAM: f32 = 3.0;
/// No more than this many scenes at once.
pub const MOST: usize = 4;
const STANDS: f32 = 1.2;
const ANGRY_SECONDS: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fright {
    /// A gun points at them.
    Aimed,
    /// Somebody shoots close by, or at the car.
    Shot,
    Rammed,
}

/// What a driver does about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    HandsUp,
    BailOut,
    /// Foot down; traffic drives on in a hurry.
    Floor,
    Angry,
}

/// The same person always does the same.
pub fn answer(seed: u32, fright: Fright) -> Answer {
    let r = chance(seed, 41);
    match fright {
        Fright::Rammed if r < 0.5 => Answer::Angry,
        Fright::Rammed => Answer::Floor,
        // Nobody sits still with raised hands while bullets fly.
        Fright::Shot if r < 0.6 => Answer::BailOut,
        Fright::Shot => Answer::Floor,
        Fright::Aimed if r < 0.45 => Answer::HandsUp,
        Fright::Aimed if r < 0.8 => Answer::BailOut,
        Fright::Aimed => Answer::Floor,
    }
}

/// What the driver can tell this frame.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
    pub speed: f32,
    /// Still aimed at, or shots close by.
    pub threat: bool,
    /// Metres to the player, and whether they are on foot.
    pub player: f32,
    pub player_on_foot: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Got out: run away. The car stays.
    Ran,
    /// Drive on, quickly if true.
    DriveOn(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    /// Stand on the brake.
    pub brake: bool,
    pub hands_up: bool,
    pub horn: bool,
    pub end: Option<End>,
}

/// One driver's scene, from the fright to its end.
#[derive(Clone, Debug)]
pub struct Scene {
    pub answer: Answer,
    time: f32,
    stood: f32,
    calm: f32,
}

impl Scene {
    pub fn new(answer: Answer) -> Scene {
        Scene { answer, time: 0.0, stood: 0.0, calm: 0.0 }
    }

    /// A worse fright while an angry driver gestures.
    pub fn frighten(&mut self, seed: u32, fright: Fright) {
        if self.answer == Answer::Angry && fright != Fright::Rammed {
            *self = Scene::new(answer(seed, fright));
        }
    }

    pub fn step(&mut self, sense: Sense, dt: f32) -> Order {
        self.time += dt;
        let stands = sense.speed < STANDS;
        self.stood = if stands { self.stood + dt } else { 0.0 };
        self.calm = if sense.threat { 0.0 } else { self.calm + dt };
        let mut order = Order { brake: true, ..Default::default() };
        // A car that cannot stop, such as one rolling down a hill, does not hold up the scene for ever.
        let ready = stands || self.time > 8.0;
        match self.answer {
            Answer::Floor => order = Order { end: Some(End::DriveOn(true)), ..Default::default() },
            Answer::BailOut if ready && self.time > 0.25 => order.end = Some(End::Ran),
            Answer::BailOut => {}
            Answer::HandsUp => {
                order.hands_up = true;
                // The gun comes to the window: they give up the car.
                if ready && self.stood > 0.6 && sense.player_on_foot && sense.player < 5.0 {
                    order.end = Some(End::Ran);
                } else if self.calm > 3.0 && sense.player > 8.0 {
                    order.end = Some(End::DriveOn(true));
                }
            }
            Answer::Angry => {
                order.horn = matches!((self.stood * 10.0) as u32, 3..=5 | 9..=14);
                if self.stood > ANGRY_SECONDS || self.time > 12.0 {
                    order.end = Some(End::DriveOn(false));
                }
            }
        }
        order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(answer: Answer, sense: impl Fn(f32) -> Sense) -> (f32, Order, bool) {
        let mut scene = Scene::new(answer);
        let (mut t, mut hands) = (0.0, false);
        loop {
            let order = scene.step(sense(t), 0.05);
            t += 0.05;
            hands |= order.hands_up;
            if order.end.is_some() || t > 60.0 {
                return (t, order, hands);
            }
        }
    }

    #[test]
    fn each_driver_has_an_answer_and_every_scene_ends() {
        let all: Vec<_> = (0..300).map(|s| answer(s, Fright::Aimed)).collect();
        for a in [Answer::HandsUp, Answer::BailOut, Answer::Floor] {
            assert!(all.iter().filter(|x| **x == a).count() > 30, "{a:?}");
        }
        assert!((0..300).all(|s| answer(s, Fright::Shot) != Answer::HandsUp));
        let far = |speed: f32, threat: bool| Sense { speed, threat, player: 20.0, player_on_foot: true };
        // Brakes first, then runs.
        let (t, order, _) = play(Answer::BailOut, |t| far(8.0 - 6.0 * t, true));
        assert!(order.end == Some(End::Ran) && (1.0..2.0).contains(&t), "{t}");
        // Hands up while the gun points; gone three seconds after it is lowered.
        let (t, order, hands) = play(Answer::HandsUp, |t| far(0.0, t < 6.0));
        assert!(hands && order.end == Some(End::DriveOn(true)) && (9.0..9.4).contains(&t), "{t}");
        // The gun at the window gets the car.
        let (_, order, _) = play(Answer::HandsUp, |t| Sense { player: 12.0 - 3.0 * t, ..far(0.0, true) });
        assert_eq!(order.end, Some(End::Ran));
        let (t, order, _) = play(Answer::Angry, |_| far(0.0, false));
        assert!(order.end == Some(End::DriveOn(false)) && t < 6.0);
        assert!(play(Answer::HandsUp, |_| far(5.0, true)).0 >= 60.0, "it does not leave while aimed at and rolling far away");
    }
}
