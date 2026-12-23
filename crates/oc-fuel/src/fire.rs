//! A pump that is hit does what a car's tank does: the first shot makes a hole, the next one into it lights it, and some seconds
//! later it blows up. A blast lights the pump beside it, but no more than two on its account, and then the station stays shut for a
//! while.

use crate::stations::{PUMPS, REACH, STATIONS};
use glam::{Vec2, Vec3};

/// As the vehicles have them: so long a hole runs, and so long it burns before it blows up.
const LEAKS: f64 = 12.0;
const FUSE: f64 = 5.0;
/// Another one's blast has lit it: time to get away.
const CHAIN_FUSE: f64 = 6.0;
/// So many more pumps may burn because of one that did.
const CHAIN: u8 = 2;
/// A blast of a car's size lights a pump this near, and burning ground one this near.
const LIGHTS: f32 = 6.6;
const TOUCHES: f32 = 2.0;
/// Somebody mends it after so long, when the player is this far away.
const MENDS: f64 = 240.0;
const AWAY: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Leaks { until: f64 },
    Burns { until: f64 },
    Burnt,
}
/// One that is not as it should be. `by` is whoever did it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hurt {
    pub station: usize,
    pub pump: usize,
    pub state: State,
    pub by: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Leak {
        at: Vec3,
        by: Option<u64>,
    },
    Fire {
        at: Vec3,
        by: Option<u64>,
    },
    Blast {
        at: Vec3,
        by: Option<u64>,
    },
    /// The soot of this station is another now.
    Soot(usize),
}

#[derive(Clone, Debug, Default)]
pub struct Fires {
    /// A handful at most.
    pub pumps: Vec<Hurt>,
    /// Since when a station is shut, and how many more of its pumps a blast may light.
    shut: [Option<(f64, u8)>; STATIONS.len()],
}

impl Fires {
    pub fn is_shut(&self, station: usize) -> bool {
        self.shut[station].is_some()
    }
    pub fn burnt(&self, station: usize) -> impl Iterator<Item = usize> + '_ {
        self.pumps.iter().filter(move |p| p.station == station && p.state == State::Burnt).map(|p| p.pump)
    }
    fn find(&mut self, (station, pump): (usize, usize)) -> Option<&mut Hurt> {
        self.pumps.iter_mut().find(|p| (p.station, p.pump) == (station, pump))
    }
    fn light(&mut self, id: (usize, usize), by: Option<u64>, until: f64, now: f64, news: &mut Vec<News>) {
        let state = State::Burns { until };
        match self.find(id) {
            Some(p) if matches!(p.state, State::Leaks { .. }) => (p.state, p.by) = (state, by.or(p.by)),
            Some(_) => return,
            None => self.pumps.push(Hurt { station: id.0, pump: id.1, state, by }),
        }
        self.shut[id.0].get_or_insert((now, CHAIN));
        news.push(News::Fire { at: STATIONS[id.0].box_of(id.1), by });
    }

    pub fn shot(&mut self, now: f64, id: (usize, usize), by: Option<u64>, news: &mut Vec<News>) {
        match self.find(id).map(|p| p.state) {
            None => {
                self.pumps.push(Hurt { station: id.0, pump: id.1, state: State::Leaks { until: now + LEAKS }, by });
                news.push(News::Leak { at: STATIONS[id.0].box_of(id.1), by });
            }
            Some(State::Leaks { .. }) => self.light(id, by, now + FUSE, now, news),
            Some(_) => {}
        }
    }

    /// The nearest pump within `reach` that does not burn yet.
    fn whole(&self, at: Vec2, reach: f32) -> Option<(usize, usize)> {
        let near = (0..STATIONS.len()).filter(|s| STATIONS[*s].middle().distance(at) < REACH + reach);
        let all = near.flat_map(|s| (0..PUMPS.len()).map(move |i| (s, i, STATIONS[s].pump(i).distance(at))));
        let burns = |s, i| self.pumps.iter().any(|p| (p.station, p.pump) == (s, i) && !matches!(p.state, State::Leaks { .. }));
        let free = all.filter(|(s, i, off)| *off < reach && !burns(*s, *i));
        free.min_by(|a, b| a.2.total_cmp(&b.2)).map(|(s, i, _)| (s, i))
    }

    /// Something blew up, one of these or anything else. 1 is a car.
    pub fn blast(&mut self, now: f64, at: Vec3, size: f32, by: Option<u64>, news: &mut Vec<News>) {
        let Some(id) = self.whole(Vec2::new(at.x, at.z), LIGHTS * size.clamp(0.3, 1.5)).filter(|_| at.y < 6.0) else { return };
        if let Some((_, left)) = &mut self.shut[id.0] {
            if *left == 0 {
                return;
            }
            *left -= 1;
        }
        self.light(id, by, now + CHAIN_FUSE, now, news);
    }

    /// The ground burns there.
    pub fn flames(&mut self, now: f64, at: Vec3, by: Option<u64>, news: &mut Vec<News>) {
        if let Some(id) = self.whole(Vec2::new(at.x, at.z), TOUCHES).filter(|_| at.y < 3.0) {
            self.light(id, by, now + FUSE, now, news);
        }
    }

    pub fn step(&mut self, now: f64, hero: Vec2, news: &mut Vec<News>) {
        if self.pumps.is_empty() {
            return;
        }
        for p in &mut self.pumps {
            if matches!(p.state, State::Burns { until } if now >= until) {
                p.state = State::Burnt;
                news.push(News::Blast { at: STATIONS[p.station].box_of(p.pump), by: p.by });
                news.push(News::Soot(p.station));
            }
        }
        self.pumps.retain(|p| !matches!(p.state, State::Leaks { until } if now >= until));
        for (s, shut) in self.shut.iter_mut().enumerate() {
            if shut.is_some_and(|(since, _)| now - since > MENDS) && STATIONS[s].middle().distance(hero) > AWAY {
                *shut = None;
                self.pumps.retain(|p| p.station != s);
                news.push(News::Soot(s));
            }
        }
    }

    /// Another game: all is well. The stations whose soot has to go.
    pub fn clear(&mut self) -> Vec<usize> {
        let sooty = (0..STATIONS.len()).filter(|s| self.burnt(*s).next().is_some()).collect();
        *self = Fires::default();
        sooty
    }
}
