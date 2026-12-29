//! Time trials on land, on the water, in the air, swimming and diving: a line of gates against the clock, with three medals.

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Land,
    Water,
    Air,
    /// Swimming at the surface, from mark to mark.
    Swim,
    /// Swimming as well, but down to what lies on the bed: it is taken with the hands, and the last mark is up at the surface.
    Dive,
}
impl Kind {
    /// Whoever swims can do both.
    pub fn suits(self, course: Kind) -> bool {
        self == course || self == Kind::Swim && course == Kind::Dive
    }
    /// What a medal pays the first time.
    pub fn pays(self, medal: Medal) -> i64 {
        let all = match self {
            Kind::Swim => [10, 15, 25],
            Kind::Dive => [20, 30, 50],
            _ => [200, 300, 600],
        };
        all[medal as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}
pub const MEDALS: [Medal; 3] = [Medal::Bronze, Medal::Silver, Medal::Gold];
impl Medal {
    pub fn name(self) -> &'static str {
        ["BRONZE", "SILVER", "GOLD"][self as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Course {
    pub name: &'static str,
    pub kind: Kind,
    /// Cars drive there anyway: the map leads from gate to gate.
    pub road: bool,
    /// x, height, z. The first is where it starts, the last where it ends.
    pub gates: &'static [[f32; 3]],
    /// How far from a gate's middle one may pass.
    pub radius: f32,
    /// The average speed in m/s that brings bronze, silver and gold.
    pub pace: [f32; 3],
}

const SEA: f32 = -1.9;
/// Over the lake, and on the bed of the harbour.
const POND: f32 = -0.15;
pub const BED: f32 = -6.5;
/// A diver's middle, over their feet.
const CHEST: f32 = 0.8;
const fn l(x: f32, z: f32) -> [f32; 3] {
    [x, POND, z]
}
const fn g(x: f32, z: f32) -> [f32; 3] {
    [x, 0.0, z]
}
const fn w(x: f32, z: f32) -> [f32; 3] {
    [x, SEA, z]
}

/// The save keeps them by their number: add new ones at the end only.
pub const COURSES: [Course; 9] = [
    Course {
        name: "The Grid Line",
        kind: Kind::Land,
        road: true,
        gates: &[
            g(75.0, 7.5),
            g(152.2, 0.0),
            g(152.2, 129.8),
            g(303.2, 129.8),
            g(303.2, 252.7),
            g(152.2, 252.7),
            g(152.2, 379.6),
            g(303.2, 379.6),
            g(448.4, 379.6),
            g(448.4, 252.7),
            g(448.4, 129.8),
            g(448.4, 0.0),
            g(303.2, 0.0),
            g(152.2, 0.0),
        ],
        radius: 9.0,
        pace: [10.5, 14.0, 18.0],
    },
    Course {
        name: "The Long Way Round",
        kind: Kind::Land,
        road: true,
        gates: &[
            g(-60.0, -596.0),
            g(-300.8, -596.3),
            g(-592.3, -596.3),
            g(-592.3, -299.0),
            g(-592.3, -153.9),
            g(-597.7, 0.0),
            g(-597.7, 212.0),
            g(-597.7, 420.0),
            g(-597.7, 525.7),
            g(-399.2, 525.7),
            g(-205.8, 525.7),
            g(0.0, 525.7),
            g(152.2, 505.7),
            g(448.4, 505.7),
            g(597.7, 505.7),
            g(597.7, 379.6),
            g(597.7, 129.8),
            g(597.7, 0.0),
            g(527.8, 0.0),
            g(527.8, -205.0),
            g(527.8, -400.0),
            g(527.8, -599.8),
            g(272.5, -599.8),
            g(0.0, -599.8),
        ],
        radius: 10.0,
        pace: [14.0, 18.5, 23.5],
    },
    Course {
        name: "Weeds and Mud",
        kind: Kind::Land,
        road: false,
        gates: &[
            g(-640.0, -420.0),
            g(-700.0, -560.0),
            g(-620.0, -700.0),
            g(-470.0, -640.0),
            g(-320.0, -730.0),
            g(-150.0, -650.0),
            g(20.0, -740.0),
            g(190.0, -660.0),
            // Past the wetland, which begins at -700.
            g(350.0, -688.0),
            g(500.0, -660.0),
            g(590.0, -630.0),
        ],
        radius: 9.0,
        pace: [13.0, 17.0, 21.5],
    },
    Course {
        name: "Harbour Slalom",
        kind: Kind::Water,
        road: false,
        gates: &[
            w(672.0, 90.0),
            w(692.0, 160.0),
            w(670.0, 235.0),
            w(698.0, 310.0),
            w(672.0, 390.0),
            w(705.0, 470.0),
            w(748.0, 400.0),
            w(715.0, 310.0),
            w(745.0, 220.0),
            w(712.0, 130.0),
            w(690.0, 50.0),
        ],
        radius: 11.0,
        pace: [11.0, 15.0, 19.5],
    },
    Course {
        name: "Round the Point",
        kind: Kind::Water,
        road: false,
        gates: &[
            // Well clear of the ferry's pier at the end of the mole.
            w(700.0, -60.0),
            w(740.0, -170.0),
            w(765.0, -320.0),
            w(880.0, -450.0),
            w(1030.0, -400.0),
            w(1120.0, -220.0),
            w(1150.0, 0.0),
            w(1080.0, 180.0),
            w(930.0, 220.0),
            w(800.0, 120.0),
            w(700.0, 0.0),
        ],
        radius: 14.0,
        pace: [13.0, 17.5, 22.0],
    },
    Course {
        name: "Roof Line",
        kind: Kind::Air,
        road: false,
        gates: &[
            [640.0, 24.0, -40.0],
            [560.0, 22.0, 0.0],
            [455.0, 20.0, 6.0],
            [448.4, 20.0, 70.0],
            [448.4, 20.0, 190.0],
            [448.4, 22.0, 316.0],
            [375.0, 24.0, 379.6],
            [303.2, 20.0, 316.0],
            [297.0, 20.0, 256.0],
            [228.0, 20.0, 252.7],
            [156.0, 20.0, 246.0],
            [152.2, 20.0, 190.0],
            [146.0, 20.0, 132.0],
            [76.0, 20.0, 129.8],
            [6.0, 20.0, 123.0],
            [0.0, 20.0, 60.0],
            [-7.0, 20.0, 4.0],
            [-100.0, 20.0, 0.0],
            [-205.0, 20.0, 0.0],
            [-292.0, 22.0, -7.0],
            [-300.0, 24.0, -75.0],
            [-300.0, 24.0, -220.0],
        ],
        radius: 12.0,
        pace: [10.0, 14.5, 19.5],
    },
    Course {
        name: "The Whole Town",
        kind: Kind::Air,
        road: false,
        gates: &[
            [-900.0, 45.0, -360.0],
            [-640.0, 80.0, -700.0],
            [-200.0, 90.0, -760.0],
            [300.0, 70.0, -720.0],
            [720.0, 50.0, -480.0],
            [900.0, 40.0, -100.0],
            [790.0, 45.0, 330.0],
            [500.0, 70.0, 700.0],
            [0.0, 90.0, 760.0],
            [-450.0, 80.0, 720.0],
            [-760.0, 60.0, 480.0],
            [-900.0, 40.0, 330.0],
        ],
        radius: 24.0,
        pace: [16.0, 24.0, 30.0],
    },
    // On the lake, from its jetty to the west end and back.
    Course {
        name: "Round the Lilies",
        kind: Kind::Swim,
        road: false,
        gates: &[
            l(-186.0, 594.0),
            l(-206.0, 607.0),
            l(-228.0, 605.0),
            l(-245.0, 599.0),
            l(-226.0, 594.0),
            l(-204.0, 592.0),
            l(-187.0, 591.0),
        ],
        radius: 2.6,
        pace: [0.8, 1.05, 1.3],
    },
    // In the harbour, beside the pontoon with the diving gear.
    Course {
        name: "Lost Overboard",
        kind: Kind::Dive,
        road: false,
        gates: &[
            [645.0, SEA, 66.0],
            [639.0, BED, 73.0],
            [628.0, BED, 78.0],
            [622.0, BED, 90.0],
            [634.0, BED, 97.0],
            [645.0, BED, 87.0],
            [645.0, SEA, 68.0],
        ],
        radius: 2.0,
        pace: [0.6, 0.85, 1.15],
    },
];

impl Course {
    pub fn gate(&self, i: usize) -> Vec3 {
        Vec3::from(self.gates[i])
    }
    pub fn start(&self) -> Vec3 {
        self.gate(0)
    }
    pub fn length(&self) -> f32 {
        self.gates.windows(2).map(|w| Vec3::from(w[0]).distance(Vec3::from(w[1]))).sum()
    }
    /// The seconds in which a medal is still won.
    pub fn time(&self, medal: Medal) -> f32 {
        (self.length() / self.pace[medal as usize]).round()
    }
    pub fn medal(&self, seconds: f32) -> Option<Medal> {
        MEDALS.into_iter().rev().find(|m| seconds <= self.time(*m))
    }
    /// How near one has to be to start: in the air nobody waits in one place.
    pub fn reach(&self) -> f32 {
        match self.kind {
            Kind::Land => self.radius,
            Kind::Water => self.radius + 4.0,
            Kind::Air => 75.0,
            Kind::Swim | Kind::Dive => 4.0,
        }
    }
    /// What one reads at the start, and the medal to win next. As with the ramps the name is last.
    pub fn hint(&self, next: Medal) -> String {
        let how = match self.kind {
            Kind::Air => "FLY THROUGH",
            Kind::Swim => "E  SWIM",
            Kind::Dive => "E  DIVE",
            _ => "E  TRIAL",
        };
        format!("{how} · {} {} · {}", next.name(), crate::clock(self.time(next), false), self.name.to_uppercase())
    }
    /// The way a gate faces: along the line there, as a yaw.
    pub fn facing(&self, i: usize) -> f32 {
        let (a, b) = (self.gate(i.saturating_sub(1)), self.gate((i + 1).min(self.gates.len() - 1)));
        (b.x - a.x).atan2(b.z - a.z)
    }
}

/// The start within reach of somebody who sits in something of this kind.
pub fn at_start(kind: Kind, at: Vec3) -> Option<usize> {
    let near =
        |c: &Course| kind.suits(c.kind) && c.start().distance(at) < c.reach() && (kind == Kind::Air || (c.start().y - at.y).abs() < 3.0);
    COURSES.iter().position(near)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Through this gate.
    Gate(usize),
    Done {
        seconds: f32,
        medal: Option<Medal>,
    },
    /// Left the vehicle, went far away, or took far too long.
    Over(&'static str),
}

/// A trial that is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub course: usize,
    /// The next gate.
    pub gate: usize,
    pub seconds: f32,
    before: Vec3,
}
impl Run {
    pub fn new(course: usize, at: Vec3) -> Run {
        Run { course, gate: 1, seconds: 0.0, before: at }
    }

    /// `kind` is what the player sits in now.
    pub fn step(&mut self, at: Vec3, kind: Option<Kind>, dt: f32) -> Option<News> {
        let c = &COURSES[self.course];
        self.seconds += dt;
        let before = std::mem::replace(&mut self.before, at);
        if !kind.is_some_and(|k| k.suits(c.kind)) {
            let swam = matches!(c.kind, Kind::Swim | Kind::Dive);
            return Some(News::Over(if swam { "YOU LEFT THE WATER" } else { "YOU GOT OUT" }));
        }
        let goal = c.gate(self.gate);
        if self.seconds > c.time(Medal::Bronze) * 2.0 {
            return Some(News::Over("OUT OF TIME"));
        }
        if at.distance(goal) > c.gate(self.gate - 1).distance(goal) + 250.0 {
            return Some(News::Over("YOU LEFT THE COURSE"));
        }
        // Whoever is fast must not jump over a gate between two frames.
        let level = |p: Vec3| {
            if c.kind == Kind::Dive {
                p + Vec3::Y * CHEST
            } else if c.kind == Kind::Air {
                p
            } else {
                p.with_y(goal.y)
            }
        };
        let (a, b) = (level(before), level(at));
        let t = ((goal - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
        if a.lerp(b, t).distance(goal) > c.radius {
            return None;
        }
        self.gate += 1;
        if self.gate < c.gates.len() {
            return Some(News::Gate(self.gate - 1));
        }
        Some(News::Done { seconds: self.seconds, medal: c.medal(self.seconds) })
    }
}
