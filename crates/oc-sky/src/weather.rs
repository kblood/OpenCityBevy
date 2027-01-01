//! Weather by a plan: a seed gives the same days at any frame rate. One kind follows another slowly; wind veers and gusts, the
//! road gets wet in minutes and dries in quarters of an hour, and a storm throws lightning. Snow is rain in the cold: the plan never
//! asks for it by name, so without a winter a seed gives the days it always gave.

use crate::{
    Roll,
    look::{Air, smooth},
    wants::Season,
};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Clear,
    Cloudy,
    Overcast,
    Rain,
    Storm,
    Fog,
    Snow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Level {
    cloud: f32,
    rain: f32,
    snow: f32,
    fog: f32,
    storm: f32,
    /// Mean wind, metres a second, and how gusty.
    wind: f32,
    gust: f32,
}

/// What a kind is like, how long it stays (seconds) and what may follow with which weight.
struct Rule {
    level: Level,
    stays: (f32, f32),
    next: &'static [(Kind, f32)],
}

impl Air {
    /// The settled weather of that name, for a sequence.
    pub fn of(name: &str) -> Option<Air> {
        let l = Kind::named(name)?.rule().level;
        let (wet, puddles) = (l.rain.max(l.fog * 0.3), l.rain * 0.7);
        let lies = if l.snow > 0.0 { 1.0 } else { 0.0 };
        Some(Air {
            cloud: l.cloud,
            rain: l.rain,
            fog: l.fog,
            storm: l.storm,
            wet,
            puddles,
            flash: 0.0,
            wind: Vec2::new(0.6, 0.8) * l.wind,
            snow: l.snow,
            cover: lies,
            cold: lies,
        })
    }
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Clear, Kind::Cloudy, Kind::Overcast, Kind::Rain, Kind::Storm, Kind::Fog, Kind::Snow];

    pub fn name(self) -> &'static str {
        ["clear", "cloudy", "overcast", "rain", "storm", "fog", "snow"][self as usize]
    }
    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    fn rule(self) -> Rule {
        use Kind::*;
        let l = |cloud, rain, fog, storm, wind, gust| Level { cloud, rain, snow: 0.0, fog, storm, wind, gust };
        match self {
            Clear => Rule {
                level: l(0.06, 0.0, 0.0, 0.0, 2.5, 0.15),
                stays: (300.0, 900.0),
                next: &[(Cloudy, 0.55), (Fog, 0.10), (Overcast, 0.10), (Rain, 0.05)],
            },
            Cloudy => Rule {
                level: l(0.52, 0.0, 0.0, 0.0, 4.0, 0.25),
                stays: (180.0, 480.0),
                next: &[(Clear, 0.35), (Overcast, 0.30), (Rain, 0.15), (Fog, 0.08)],
            },
            Overcast => Rule {
                level: l(0.88, 0.0, 0.04, 0.0, 4.5, 0.25),
                stays: (180.0, 420.0),
                next: &[(Cloudy, 0.25), (Rain, 0.35), (Fog, 0.15), (Clear, 0.10), (Storm, 0.05)],
            },
            Rain => Rule {
                level: l(0.92, 0.55, 0.08, 0.0, 6.0, 0.4),
                stays: (150.0, 420.0),
                next: &[(Overcast, 0.40), (Cloudy, 0.15), (Storm, 0.20), (Fog, 0.10), (Clear, 0.05)],
            },
            Storm => Rule {
                level: l(1.0, 1.0, 0.14, 1.0, 12.0, 0.9),
                stays: (90.0, 240.0),
                next: &[(Rain, 0.65), (Overcast, 0.25), (Cloudy, 0.10)],
            },
            Fog => Rule {
                level: l(0.55, 0.0, 1.0, 0.0, 1.2, 0.05),
                stays: (150.0, 360.0),
                next: &[(Clear, 0.40), (Cloudy, 0.35), (Overcast, 0.20), (Rain, 0.05)],
            },
            // It stays as long as rain does, and the same comes after it.
            Snow => {
                Rule { level: Level { snow: 0.7, ..l(0.92, 0.0, 0.08, 0.0, 4.0, 0.35) }, stays: Rain.rule().stays, next: Rain.rule().next }
            }
        }
    }
}

/// One lightning strike: up to three strokes close together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub seconds: f64,
    pub strokes: u8,
    pub gap: f32,
    pub power: f32,
    pub distance: f32,
    pub bearing: f32,
}
impl Strike {
    /// From the listener, on the ground.
    pub fn way(&self) -> Vec2 {
        Vec2::new(self.bearing.sin(), self.bearing.cos())
    }
    pub fn flash(&self, seconds: f64) -> f32 {
        (0..self.strokes)
            .map(|i| {
                let age = (seconds - self.seconds) as f32 - i as f32 * self.gap;
                if age < 0.0 { 0.0 } else { self.power * (1.0 - 0.28 * i as f32) * (-age / 0.055).exp() }
            })
            .sum()
    }
}

/// The part of the weather worth saving.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub kind: Kind,
    pub wet: f32,
    pub puddles: f32,
    /// Older saves know no snow.
    #[serde(default)]
    pub cover: f32,
}

const TICK: f32 = 0.25;
/// In an ordinary year one rain in so many comes down as snow.
const RARE: f32 = 1.0 / 8.0;
/// While this much still lies it is cold, and all rain is snow.
const LIES: f32 = 0.2;
/// An order that takes no longer than this finds the snow already on the ground.
const AT_ONCE: f32 = 0.5;

#[derive(Clone, Debug)]
pub struct Skies {
    kind: Kind,
    from: Level,
    /// Seconds into the change, and how long it takes; then how long the kind stays.
    turned: f32,
    turning: f32,
    stays: f32,
    /// A mission or a debug key keeps this kind.
    held: bool,
    wet: f32,
    puddles: f32,
    cover: f32,
    season: Season,
    heading: f32,
    goal: f32,
    phases: [f32; 4],
    /// Four streams, so that one more gust never changes the plan.
    plan: Roll,
    blow: Roll,
    bolts: Roll,
    cold: Roll,
    next_bolt: Option<f32>,
    pub strikes: Vec<Strike>,
    seconds: f64,
    rest: f32,
    /// The season whose odds the turns pick from, when the seasons are on; `None` is each kind's own `next`.
    odds: Option<crate::season::Season>,
}

/// The odds of what comes next in each season, from docs/SEASONS.md. Each table adds up to 1.
pub fn season_odds(season: crate::season::Season) -> &'static [(Kind, f32)] {
    use crate::season::Season::*;
    match season {
        Spring => &[(Kind::Rain, 0.35), (Kind::Clear, 0.30), (Kind::Cloudy, 0.25), (Kind::Storm, 0.05), (Kind::Fog, 0.05)],
        Summer => &[(Kind::Clear, 0.55), (Kind::Cloudy, 0.15), (Kind::Storm, 0.15), (Kind::Rain, 0.10), (Kind::Fog, 0.05)],
        Autumn => &[(Kind::Overcast, 0.30), (Kind::Storm, 0.25), (Kind::Rain, 0.20), (Kind::Cloudy, 0.15), (Kind::Clear, 0.10)],
        Winter => &[(Kind::Overcast, 0.30), (Kind::Clear, 0.20), (Kind::Snow, 0.20), (Kind::Fog, 0.15), (Kind::Rain, 0.15)],
    }
}

/// The kind a turn picks from `roll` (0 to 1) in a season. Snow is left out unless `snows`, and the rest share its odds in proportion.
pub fn season_pick(season: crate::season::Season, snows: bool, roll: f32) -> Kind {
    let table = season_odds(season).iter().filter(|(kind, _)| snows || *kind != Kind::Snow);
    let total: f32 = table.clone().map(|(_, w)| w).sum();
    let mut pick = roll * total;
    let mut last = Kind::Clear;
    for (kind, weight) in table {
        pick -= weight;
        last = *kind;
        if pick < 0.0 {
            return *kind;
        }
    }
    last
}

impl Skies {
    pub fn new(seed: u64) -> Skies {
        let mut plan = Roll(seed);
        let mut blow = Roll(seed ^ 0x5711_AD5E_ED00_0001);
        let kind = Kind::Clear;
        let (low, high) = kind.rule().stays;
        let heading = blow.between(0.0, TAU);
        Skies {
            kind,
            from: kind.rule().level,
            turned: 1.0,
            turning: 1.0,
            stays: plan.between(low, high),
            held: false,
            wet: 0.0,
            puddles: 0.0,
            cover: 0.0,
            season: Season::Mild,
            heading,
            goal: heading,
            phases: std::array::from_fn(|_| blow.between(0.0, TAU)),
            plan,
            blow,
            bolts: Roll(seed ^ 0xB017_0000_B017_0000),
            cold: Roll(seed ^ 0xC01D_0000_0000_C01D),
            next_bolt: None,
            strikes: Vec::new(),
            seconds: 0.0,
            rest: 0.0,
            odds: None,
        }
    }

    /// Sets the season whose odds the turns pick from (`None` for the kinds' own, as before the seasons).
    pub fn set_odds(&mut self, odds: Option<crate::season::Season>) {
        self.odds = odds;
    }

    /// The snow setting the plan was given: Mild (off), Rare or Winter. The seasons do not change it.
    pub fn snow_setting(&self) -> Season {
        self.season
    }

    pub fn resume(seed: u64, saved: Saved) -> Skies {
        let mut skies = Skies::new(seed);
        skies.kind = saved.kind;
        skies.from = saved.kind.rule().level;
        skies.wet = saved.wet.clamp(0.0, 1.0);
        skies.puddles = saved.puddles.clamp(0.0, 1.0);
        skies.cover = saved.cover.clamp(0.0, 1.0);
        skies
    }
    pub fn saved(&self) -> Saved {
        Saved { kind: self.kind, wet: self.wet, puddles: self.puddles, cover: self.cover }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Turns to a kind within `seconds`; `hold` keeps it until the next order. Snow at once is snow that lies there already, and any
    /// other weather at once finds none, nor a road wet from it.
    pub fn order(&mut self, kind: Kind, seconds: f32, hold: bool) {
        self.turn(kind, seconds.max(0.01));
        self.held = hold;
        if seconds < AT_ONCE {
            if kind == Kind::Snow {
                self.cover = 1.0;
            } else if self.cover > 0.0 {
                (self.cover, self.wet, self.puddles) = (0.0, 0.0, 0.0);
            }
        }
    }
    /// How much winter the player wants. Whoever wants none sees the end of a snowfall soon, unless somebody ordered it.
    pub fn set_season(&mut self, season: Season) {
        self.season = season;
        if season == Season::Mild && self.kind == Kind::Snow && !self.held {
            self.turn(Kind::Overcast, 20.0);
        }
    }
    /// Lets the plan go on.
    pub fn release(&mut self) {
        self.held = false;
    }

    fn turn(&mut self, kind: Kind, seconds: f32) {
        self.from = self.level();
        self.kind = kind;
        (self.turned, self.turning) = (0.0, seconds);
        let (low, high) = kind.rule().stays;
        self.stays = self.plan.between(low, high);
        self.goal = self.heading + self.blow.both() * FRAC_PI_2;
    }

    /// Clouds come before the rain and stay after it; lightning needs a storm that is nearly there.
    fn level(&self) -> Level {
        let (a, b) = (self.from, self.kind.rule().level);
        let t = ((self.turned + self.rest) / self.turning).clamp(0.0, 1.0);
        let ease = |a: f32, b: f32, up: (f32, f32), down: (f32, f32)| {
            let (low, high) = if b > a { up } else { down };
            a + (b - a) * smooth(low, high, t)
        };
        let whole = (0.0, 1.0);
        Level {
            cloud: ease(a.cloud, b.cloud, whole, whole),
            rain: ease(a.rain, b.rain, (0.3, 1.0), (0.0, 0.7)),
            snow: ease(a.snow, b.snow, (0.3, 1.0), (0.0, 0.7)),
            fog: ease(a.fog, b.fog, whole, whole),
            storm: ease(a.storm, b.storm, (0.5, 1.0), (0.0, 0.5)),
            wind: ease(a.wind, b.wind, whole, whole),
            gust: ease(a.gust, b.gust, whole, whole),
        }
    }

    /// Goes on by `dt` in fixed ticks. Strikes that begin are also added to `new`.
    pub fn advance(&mut self, dt: f32, new: &mut Vec<Strike>) {
        self.rest += dt.clamp(0.0, 30.0);
        while self.rest >= TICK {
            self.rest -= TICK;
            self.strikes.retain(|s| self.seconds - s.seconds < 1.0);
            let before = self.strikes.len();
            self.tick();
            new.extend_from_slice(&self.strikes[before..]);
        }
    }

    /// What the plan wants, as snow if it is cold enough for that.
    fn frozen(&mut self, kind: Kind) -> Kind {
        if !matches!(kind, Kind::Rain | Kind::Storm) {
            return kind;
        }
        let luck = self.cold.unit() < RARE;
        let snows = match self.season {
            Season::Mild => false,
            Season::Rare => luck || self.kind == Kind::Snow || self.cover > LIES,
            Season::Winter => true,
        };
        if snows { Kind::Snow } else { kind }
    }

    fn tick(&mut self) {
        self.seconds += TICK as f64;
        self.turned += TICK;
        if self.turned > self.turning && !self.held {
            self.stays -= TICK;
            if self.stays <= 0.0 {
                let kind = match self.odds {
                    Some(season) => season_pick(season, self.season != Season::Mild, self.plan.unit()),
                    None => {
                        let next = self.kind.rule().next;
                        let mut pick = self.plan.unit() * next.iter().map(|n| n.1).sum::<f32>();
                        next.iter()
                            .find(|n| {
                                pick -= n.1;
                                pick < 0.0
                            })
                            .unwrap_or(&next[0])
                            .0
                    }
                };
                let seconds = self.plan.between(40.0, 80.0);
                // With the seasons on, snow comes only in winter: no rain turns to snow in spring, summer or autumn.
                let kind = if self.odds.is_some_and(|s| s != crate::season::Season::Winter) { kind } else { self.frozen(kind) };
                self.turn(kind, seconds);
            }
        }
        let now = self.level();
        self.heading += (self.goal - self.heading) * (1.0 - (-TICK / 45.0).exp());

        // ---- the snow on everything: there in three or four minutes, gone in eight to twelve, and the road is wet from it
        let melts = if now.snow > 0.02 {
            self.cover += now.snow / 150.0 * TICK;
            0.35
        } else {
            let warm = match self.season {
                Season::Mild => 12.0,
                Season::Rare => 1.0,
                Season::Winter => 0.15,
            };
            self.cover -= (1.0 - 0.4 * now.cloud + 6.0 * now.rain) * warm / 480.0 * TICK;
            0.6 * smooth(0.0, 0.3, self.cover)
        };
        self.cover = self.cover.clamp(0.0, 1.0);
        self.wet += (melts - self.wet).max(0.0) * 0.08 * TICK;

        // ---- the road
        if now.rain < 0.05 {
            let dry = (1.0 + 0.5 * now.wind / 12.0) * (1.0 - 0.6 * now.cloud);
            self.wet -= TICK / 240.0 * dry;
            self.puddles -= TICK / 700.0 * dry;
        }
        self.wet += (now.rain * 0.05 + now.fog * 0.002) * TICK;
        self.puddles = (self.puddles + (now.rain - 0.22).max(0.0) / 150.0 * TICK).clamp(0.0, 1.0);
        self.wet = self.wet.clamp(0.9 * self.puddles, 1.0);

        // ---- lightning
        if now.storm <= 0.2 {
            self.next_bolt = None;
            return;
        }
        let mean = 45.0 + (8.0 - 45.0) * now.storm;
        let wait = |bolts: &mut Roll| (-(1.0 - bolts.unit()).ln() * mean).clamp(2.0, 80.0);
        let left = self.next_bolt.unwrap_or_else(|| wait(&mut self.bolts)) - TICK;
        self.next_bolt = Some(if left > 0.0 { left } else { wait(&mut self.bolts) });
        if left <= 0.0 {
            let b = &mut self.bolts;
            let far = b.unit();
            let distance = 250.0 + far * far * 6000.0;
            self.strikes.push(Strike {
                seconds: self.seconds,
                strokes: 1 + (b.unit() * 3.0) as u8,
                gap: b.between(0.09, 0.21),
                power: ((0.45 + 0.55 * b.unit()) * (1.15 - distance / 9000.0)).clamp(0.15, 1.0),
                distance,
                bearing: b.between(0.0, TAU),
            });
        }
    }

    /// Seconds since this sky began, as [`Strike::seconds`] counts them.
    pub fn now(&self) -> f64 {
        self.seconds + self.rest as f64
    }

    pub fn air(&self) -> Air {
        let l = self.level();
        // Sines of the clock: smooth, never twice the same, and free of the frame rate.
        let t = self.now();
        let wave = |speed: f64, k: usize| ((t * speed + self.phases[k] as f64) % std::f64::consts::TAU).sin() as f32;
        let n = 0.5 + 0.5 * (0.5 * wave(0.9, 0) + 0.3 * wave(2.1, 1) + 0.2 * wave(4.7, 2));
        let speed = l.wind * (0.8 + 0.4 * n + 1.1 * smooth(0.45, 0.95, n) * l.gust);
        let heading = self.heading + 0.3 * wave(0.05, 3);
        Air {
            cloud: l.cloud,
            rain: l.rain,
            fog: l.fog,
            storm: l.storm,
            wet: self.wet,
            puddles: self.puddles,
            flash: self.strikes.iter().map(|s| s.flash(t)).sum::<f32>().min(1.0),
            wind: Vec2::new(heading.sin(), heading.cos()) * speed,
            snow: l.snow,
            cover: self.cover,
            cold: if self.season == Season::Winter { 1.0 } else { smooth(0.05, 0.3, l.snow.max(self.cover)) },
        }
    }
}
