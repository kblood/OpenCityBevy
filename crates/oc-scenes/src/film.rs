//! A sequence set up in the city: every place is known, and any second of it can be asked for.

use crate::{
    scene::{Camera, Card, Does, Ease, Face, Kind, Place, Role, Scene, Shot, line_seconds},
    track::{Pace, Track, turn, yaw},
};
use glam::{Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::World;

/// The water of the bay.
pub const SEA: f32 = -2.0;
const LENS: f32 = 45.0;
/// Eyes of somebody who stands.
const RISE: f32 = 1.4;
/// How fast somebody who has arrived turns round, radians a second.
const TURNS: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// The index in [`Film::cast`].
    Cast(usize),
    /// A passer-by of the running shot, by its index.
    Extra(usize),
}

/// Where somebody is at a moment, and what they do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub who: Who,
    pub at: Vec3,
    pub yaw: f32,
    /// Nose up, and the right wing down; only for what flies.
    pub pitch: f32,
    pub bank: f32,
    pub velocity: Vec3,
    pub does: Does,
    /// In this car of the cast, on this seat.
    pub seat: Option<(usize, u8)>,
    /// On its way somewhere in this shot, also while it still stands or stands again: a vehicle needs somebody at the wheel.
    pub goes: bool,
    pub lights: bool,
    pub siren: bool,
    pub blinker: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Person,
    Car,
    Boat,
    Plane,
}
impl From<&Kind<'_>> for Body {
    fn from(kind: &Kind) -> Body {
        match kind {
            Kind::You | Kind::Person(_) => Body::Person,
            Kind::Car(_) => Body::Car,
            Kind::Boat(_) => Body::Boat,
            Kind::Plane(_) => Body::Plane,
        }
    }
}

#[derive(Clone, Debug)]
enum Way {
    Stand(Vec3),
    Go { track: Track, pace: Pace, from: f32 },
    Sit { car: usize, seat: u8 },
}
#[derive(Clone, Copy, Debug)]
enum Facing {
    Way,
    Angle(f32),
    /// The index in the shot.
    Role(usize),
}

/// Somebody's part in a shot.
#[derive(Clone, Debug)]
pub struct Going {
    pub who: Who,
    pub body: Body,
    way: Way,
    /// Its height is the ground's, wherever it goes.
    grounded: bool,
    face: Facing,
    does: Does,
    lights: bool,
    siren: bool,
    blinker: i8,
}

impl Going {
    /// A passer-by, on foot or in a car.
    pub fn passer(who: Who, body: Body, track: Track, pace: Pace, from: f32) -> Going {
        let way = if track.length() < 0.01 { Way::Stand(track.at(0.0)) } else { Way::Go { track, pace, from } };
        Going { who, body, way, grounded: true, face: Facing::Way, does: Does::Nothing, lights: false, siren: false, blinker: 0 }
    }
    pub fn doing(mut self, does: Does, yaw: Option<f32>) -> Going {
        self.does = does;
        self.face = yaw.map_or(self.face, Facing::Angle);
        self
    }

    fn place(&self, t: f32) -> Vec3 {
        match &self.way {
            Way::Stand(at) => *at,
            Way::Go { track, pace, from } => track.at(pace.after(t - from, track.length()).0),
            Way::Sit { .. } => Vec3::ZERO,
        }
    }

    pub(crate) fn pose(&self, all: &[Going], t: f32, world: &World) -> Pose {
        let mut pose = Pose {
            who: self.who,
            at: self.place(t),
            yaw: 0.0,
            pitch: 0.0,
            bank: 0.0,
            velocity: Vec3::ZERO,
            does: self.does,
            seat: None,
            goes: matches!(self.way, Way::Go { .. }),
            lights: self.lights,
            siren: self.siren,
            blinker: self.blinker,
        };
        let wanted = match self.face {
            Facing::Way => None,
            Facing::Angle(yaw) => Some(yaw),
            Facing::Role(other) => Some(yaw(all[other].place(t).xz() - pose.at.xz())),
        };
        match &self.way {
            Way::Stand(_) => pose.yaw = wanted.unwrap_or(0.0),
            Way::Sit { car, seat } => pose.seat = Some((*car, *seat)),
            Way::Go { track, pace, from } => {
                let length = track.length();
                let (s, speed) = pace.after(t - from, length);
                let reach = match self.body {
                    Body::Person => 0.3,
                    Body::Car => 1.2,
                    Body::Boat => 3.0,
                    Body::Plane => 6.0,
                };
                let way = track.way(s, reach);
                pose.yaw = yaw(way.xz());
                pose.velocity = way * speed;
                if self.body == Body::Plane {
                    pose.pitch = way.y.clamp(-1.0, 1.0).asin();
                    // As steep as the bend and the speed ask for.
                    let bend = turn(track.yaw(s - 10.0, reach), track.yaw(s + 10.0, reach)) / 20.0;
                    pose.bank = (-bend * speed * speed / 9.81).atan().clamp(-0.9, 0.9);
                }
                if let Some(wanted) = wanted.filter(|_| speed == 0.0 && t > *from) {
                    let since = t - from - pace.seconds(length);
                    let most = TURNS * since.max(0.0);
                    pose.yaw += turn(pose.yaw, wanted).clamp(-most, most);
                }
            }
        }
        if self.grounded {
            pose.at.y = match self.body {
                Body::Person => world.ground(pose.at.xz(), 1.2, 0.1),
                Body::Car => world.ground(pose.at.xz(), 0.6, 0.0),
                Body::Boat | Body::Plane => SEA,
            };
        }
        pose
    }
}

#[derive(Clone, Debug)]
enum Rail {
    Still(Vec3),
    Slide(Vec3, Vec3),
    Path(Track),
    Orbit { round: Vec3, radius: f32, height: f32, degrees: [f32; 2] },
    Follow { role: usize, behind: f32, up: f32, side: f32 },
}
#[derive(Clone, Copy, Debug)]
enum Aim {
    At(Vec3, Vec3),
    Role(usize, f32),
}

/// A shot whose places are settled.
#[derive(Clone, Debug)]
pub struct Cut {
    /// Seconds from the beginning of the film.
    pub start: f32,
    pub shot: Shot,
    pub going: Vec<Going>,
    pub sounds: Vec<(f32, String, Option<Vec3>)>,
    rail: Rail,
    aim: Aim,
}

/// What the camera sees with, and what stands on the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame<'a> {
    pub shot: usize,
    /// Seconds into the shot.
    pub t: f32,
    pub eye: Vec3,
    pub look: Vec3,
    /// Radians from top to bottom.
    pub lens: f32,
    pub hour: Option<f32>,
    pub weather: Option<&'a str>,
    /// 0 is the picture, 1 is black.
    pub black: f32,
    pub line: Option<&'a str>,
    /// How much of the card is there, 0 to 1.
    pub card: Option<(&'a Card, f32)>,
    /// How far the camera has flown to the game's own, 0 to 1.
    pub home: f32,
    /// The camera ends in the game in this shot.
    pub homing: bool,
}

#[derive(Clone, Debug)]
pub struct Film {
    pub id: String,
    pub seconds: f32,
    pub scene: Scene,
    /// The names of the cast, in the order of [`Who::Cast`].
    pub cast: Vec<String>,
    pub cuts: Vec<Cut>,
}

fn smooth(t: f32) -> f32 {
    Ease::Both.of(t)
}

impl Film {
    /// `anchor` knows the named places. The short version is `None` when nothing is left of it.
    pub fn settle(scene: &Scene, short: bool, anchor: &dyn Fn(&str) -> Option<Vec3>) -> Result<Option<Film>, String> {
        let cast: Vec<String> = scene.cast.keys().cloned().collect();
        let mut film = Film { id: scene.id.clone(), seconds: 0.0, scene: scene.clone(), cast, cuts: vec![] };
        for (i, shot) in scene.shots.iter().enumerate().filter(|(_, s)| s.short || !short) {
            let cut = film.cut(shot, anchor).map_err(|e| format!("{}: shot {i}: {e}", scene.id))?;
            film.seconds += shot.seconds;
            film.cuts.push(cut);
        }
        Ok((!film.cuts.is_empty()).then_some(film))
    }

    fn cut(&self, shot: &Shot, anchor: &dyn Fn(&str) -> Option<Vec3>) -> Result<Cut, String> {
        let find = |place: &Place| -> Result<(Vec3, bool), String> {
            Ok(match place {
                Place::Ground([x, z]) => (Vec3::new(*x, 0.0, *z), true),
                Place::Exact(p) => (Vec3::from(*p), false),
                Place::Named(name) => (anchor(name).ok_or_else(|| format!("no place is called {name}"))?, true),
            })
        };
        let role = |who: &str| shot.act.iter().position(|r| r.who == who).ok_or_else(|| format!("{who} is not there"));
        let part = |who: &str| self.cast.iter().position(|c| c == who).ok_or_else(|| format!("{who} is not in the cast"));
        let going = |r: &Role| -> Result<Going, String> {
            let who = part(&r.who)?;
            let body = Body::from(&self.scene.cast[&r.who].kind()?);
            let places = r.path.iter().chain(&r.at).map(&find).collect::<Result<Vec<_>, _>>()?;
            let grounded = places.iter().all(|p| p.1);
            let points: Vec<Vec3> = places.into_iter().map(|p| p.0).collect();
            let way = if let Some(car) = &r.inside {
                Way::Sit { car: part(car)?, seat: r.seat }
            } else if points.len() == 1 {
                Way::Stand(points[0])
            } else {
                // Somebody on foot turns on the spot; wheels, keels and wings need a bend.
                let track = if body == Body::Person { Track::straight(&points) } else { Track::smooth(&points) };
                let speed = r.speed.unwrap_or(track.length() / (shot.seconds - r.from).max(0.1));
                Way::Go { track, pace: Pace { speed, starts: r.starts, stops: r.stops || body == Body::Person }, from: r.from }
            };
            let face = match &r.face {
                None => Facing::Way,
                Some(Face::Degrees(d)) => Facing::Angle(d.to_radians()),
                Some(Face::Somebody(other)) => Facing::Role(role(other)?),
            };
            let Role { does, lights, siren, blinker, .. } = *r;
            Ok(Going { who: Who::Cast(who), body, way, grounded, face, does, lights, siren, blinker })
        };
        let c = &shot.camera;
        let rail = if let Some(from) = c.from {
            c.to.map_or(Rail::Still(from), |to| Rail::Slide(from, to))
        } else if let Some(round) = c.orbit {
            let (radius, height) = (c.radius.unwrap_or(6.0), c.height.unwrap_or(2.0));
            Rail::Orbit { round, radius, height, degrees: c.degrees.unwrap_or([0.0, 90.0]) }
        } else if let Some(who) = &c.follow {
            Rail::Follow { role: role(who)?, behind: c.behind.unwrap_or(6.0), up: c.up.unwrap_or(2.2), side: c.side.unwrap_or(0.0) }
        } else {
            Rail::Path(Track::smooth(&c.path))
        };
        let rise = c.rise.unwrap_or(RISE);
        let aim = match (&c.look, &c.watch, &c.follow) {
            (Some(look), ..) => Aim::At(*look, c.look_to.unwrap_or(*look)),
            (_, Some(who), _) | (_, _, Some(who)) => Aim::Role(role(who)?, rise),
            _ => return Err("the camera looks nowhere".into()),
        };
        let sounds = shot
            .sounds
            .iter()
            .map(|noise| {
                let (at, name, place) = noise.parts();
                Ok((at, name.to_string(), place.map(find).transpose()?.map(|p| p.0)))
            })
            .collect::<Result<_, String>>()?;
        let going = shot.act.iter().map(going).collect::<Result<_, _>>()?;
        Ok(Cut { start: self.seconds, shot: shot.clone(), going, sounds, rail, aim })
    }

    /// Which shot runs at this second, and how long it has.
    pub fn when(&self, t: f32) -> (usize, f32) {
        let i = self.cuts.partition_point(|c| c.start <= t).max(1) - 1;
        (i, (t - self.cuts[i].start).clamp(0.0, self.cuts[i].shot.seconds))
    }

    pub fn frame(&self, t: f32, world: &World) -> Frame<'_> {
        let (i, t) = self.when(t);
        let cut = &self.cuts[i];
        let (shot, camera) = (&cut.shot, &cut.shot.camera);
        let (eye, look) = cut.camera(t, world);
        let part = camera.ease.of(t / shot.seconds);
        let lens = camera.lens.unwrap_or(LENS);
        let lens = lens + (camera.lens_to.unwrap_or(lens) - lens) * part;
        let [fade_in, fade_out] = shot.fade;
        let mut black: f32 = 0.0;
        if fade_in > 0.0 {
            black = 1.0 - t / fade_in;
        }
        if fade_out > 0.0 {
            black = black.max(1.0 - (shot.seconds - t) / fade_out);
        }
        let line = shot.lines.iter().rfind(|(at, text)| t >= *at && t < at + line_seconds(text)).map(|l| l.1.as_str());
        let card = shot.card.as_ref().and_then(|card| {
            let since = t - card.at;
            let there = (since / 0.5).min((card.seconds - since) / 0.5).min(1.0);
            (there > 0.0).then_some((card, there))
        });
        Frame {
            shot: i,
            t,
            eye,
            look,
            lens: lens.to_radians(),
            hour: shot.hour.or(self.scene.hour),
            weather: shot.weather.as_deref().or(self.scene.weather.as_deref()),
            black: black.clamp(0.0, 1.0),
            line,
            card,
            home: camera.home.map_or(0.0, |home| smooth(1.0 - (shot.seconds - t) / home.max(0.1))),
            homing: camera.home.is_some(),
        }
    }

    /// Everybody of the running shot, in the order of [`Cut::going`].
    pub fn poses(&self, t: f32, world: &World, poses: &mut Vec<Pose>) {
        let (i, t) = self.when(t);
        self.cuts[i].poses(t, world, poses);
    }
}

impl Cut {
    pub fn poses(&self, t: f32, world: &World, poses: &mut Vec<Pose>) {
        poses.clear();
        poses.extend(self.going.iter().map(|g| g.pose(&self.going, t, world)));
    }

    /// The eye, and what it looks at.
    pub fn camera(&self, t: f32, world: &World) -> (Vec3, Vec3) {
        let camera: &Camera = &self.shot.camera;
        let part = camera.ease.of(t / self.shot.seconds);
        let somebody = |role: usize| self.going[role].pose(&self.going, t, world);
        let eye = match &self.rail {
            Rail::Still(at) => *at,
            Rail::Slide(from, to) => from.lerp(*to, part),
            Rail::Path(track) => track.at(track.length() * part),
            Rail::Orbit { round, radius, height, degrees: [a, b] } => {
                let angle = (a + (b - a) * part).to_radians();
                *round + Vec3::new(angle.sin() * radius, *height, angle.cos() * radius)
            }
            Rail::Follow { role, behind, up, side } => {
                let pose = somebody(*role);
                // Swings round later than who it follows, and does not feel the kerb.
                let ahead = match &self.going[*role].way {
                    Way::Go { track, pace, from } => track.way(pace.after(t - from, track.length()).0 - behind * 0.5, 4.0).xz(),
                    _ => Vec2::new(pose.yaw.sin(), pose.yaw.cos()),
                };
                let ahead = ahead.normalize_or(Vec2::Y);
                let floor = if self.going[*role].grounded && pose.at.y > -0.5 { 0.1 } else { pose.at.y };
                let on = pose.at.xz() - ahead * *behind + Vec2::new(-ahead.y, ahead.x) * *side;
                Vec3::new(on.x, floor + up, on.y)
            }
        };
        let look = match self.aim {
            Aim::At(from, to) => from.lerp(to, part),
            Aim::Role(role, rise) => {
                let pose = somebody(role);
                let floor = if self.going[role].grounded && (0.0..0.4).contains(&pose.at.y) { 0.1 } else { pose.at.y };
                Vec3::new(pose.at.x, floor + rise, pose.at.z)
            }
        };
        (eye, look)
    }
}

// ---- what can be wrong with it in the city ------------------------------------------------------------------------------

/// How near the camera may come to anything solid.
const LENS_ROOM: f32 = 0.25;

/// How much of a car, boat or aircraft is in the way: half its width, height and half its length.
fn bulk(body: Body) -> Vec3 {
    match body {
        Body::Person => Vec3::new(0.3, 1.9, 0.3),
        Body::Car => Vec3::new(1.0, 1.7, 2.4),
        Body::Boat => Vec3::new(1.6, 3.0, 5.0),
        Body::Plane => Vec3::new(5.0, 2.5, 4.5),
    }
}

/// How far a point on the ground is from somebody's outline; below zero it is within.
pub fn apart(p: Vec2, pose: &Pose, body: Body) -> f32 {
    let half = bulk(body);
    let (d, ahead) = (p - pose.at.xz(), Vec2::new(pose.yaw.sin(), pose.yaw.cos()));
    let out = Vec2::new(d.perp_dot(ahead).abs() - half.x, d.dot(ahead).abs() - half.z);
    if out.max_element() < 0.0 { out.max_element() } else { out.max(Vec2::ZERO).length() }
}

/// Do two of them touch, with this much air between them?
pub fn touch(a: (&Pose, Body), b: (&Pose, Body), air: f32) -> bool {
    if (a.0.at.y - b.0.at.y).abs() > 2.0 {
        return false;
    }
    let (ra, rb) = (bulk(a.1).z, bulk(b.1).z);
    let gap = a.0.at.xz().distance(b.0.at.xz());
    if gap > 1.5 * (ra + rb) + air {
        return false;
    }
    // Points along the longer one's middle against the other's outline: near enough for a picture.
    let near = |a: (&Pose, Body), b: (&Pose, Body)| {
        let half = bulk(a.1);
        let ahead = Vec2::new(a.0.yaw.sin(), a.0.yaw.cos());
        let reach = half.z - half.x;
        (-2..=2).any(|k| apart(a.0.at.xz() + ahead * reach * k as f32 / 2.0, b.0, b.1) < half.x + air)
    };
    near(a, b) || near(b, a)
}

/// Does this body fit where it is, between everything that stands there?
pub fn fits(pose: &Pose, body: Body, world: &World) -> bool {
    let at = pose.at;
    let clear = |p: Vec2, radius: f32, low: f32, high: f32| world.slide(p, radius, low, high).1.is_none();
    match body {
        Body::Person => clear(at.xz(), 0.22, at.y + 0.45, at.y + 1.7),
        Body::Car | Body::Boat => {
            let ahead = Vec2::new(pose.yaw.sin(), pose.yaw.cos());
            [-1.4, 0.0, 1.4].iter().all(|k| clear(at.xz() + ahead * *k, 0.85, at.y + 0.4, at.y + 1.3))
        }
        Body::Plane => at.y < SEA + 0.5 || clear(at.xz(), 5.0, at.y - 1.0, at.y + 2.5),
    }
}

/// The line of sight is free up to `short` of the end. Leaves hide too.
pub fn sees(eye: Vec3, at: Vec3, short: f32, world: &World) -> bool {
    let (way, far) = ((at - eye).normalize_or_zero(), at.distance(eye) - short);
    if far <= 0.0 {
        return true;
    }
    let in_leaves = |s: f32| {
        let p = eye + way * s;
        let top = world.treetop(p.xz(), 0.0);
        p.y < top && p.y > top * 0.35
    };
    world.sweep(eye, way, far, 0.0) >= far - 0.01 && !(0..(far / 0.8) as usize).any(|k| in_leaves(k as f32 * 0.8))
}

impl Film {
    /// Everything that would look wrong, each said once. Slow; for tests.
    pub fn faults(&self, world: &World) -> Vec<String> {
        let mut faults: Vec<String> = vec![];
        let mut say = |shot: usize, t: f32, what: String| {
            let start = format!("{} shot {shot}: {what}", self.id);
            if !faults.iter().any(|f| f.starts_with(&start)) {
                faults.push(format!("{start} at {t:.1} s"));
            }
        };
        let mut poses = vec![];
        for (n, cut) in self.cuts.iter().enumerate() {
            let shot = &cut.shot;
            let (mut seen, mut all, mut last) = (0, 0, None::<Vec3>);
            let name = |i: usize| match cut.going[i].who {
                Who::Cast(c) => self.cast[c].clone(),
                Who::Extra(e) => format!("passer-by {e}"),
            };
            for k in 0..=(shot.seconds * 20.0) as usize {
                let t = k as f32 * 0.05;
                cut.poses(t, world, &mut poses);
                let (eye, look) = cut.camera(t, world);
                if eye.y < 60.0 {
                    let stands = world.ground(eye.xz(), eye.y + LENS_ROOM, LENS_ROOM);
                    if stands > eye.y - LENS_ROOM || world.slide(eye.xz(), LENS_ROOM, eye.y - LENS_ROOM, eye.y + LENS_ROOM).1.is_some() {
                        say(n, t, "the camera is in something solid".into());
                    }
                    let top = world.treetop(eye.xz(), 0.3);
                    if eye.y < top && eye.y > top * 0.3 {
                        say(n, t, "the camera is in a tree".into());
                    }
                    if eye.y < SEA + 0.4 {
                        say(n, t, "the camera is under water".into());
                    }
                }
                if let Some(last) = last.replace(eye)
                    && last.distance(eye) > 0.01
                    && !sees(last, eye, 0.0, world)
                {
                    say(n, t, "the camera goes through something".into());
                }
                if eye.distance(look) < 0.5 {
                    say(n, t, "the camera looks at itself".into());
                }
                if let Aim::Role(role, _) = cut.aim {
                    let room = bulk(cut.going[role].body).z + 0.4;
                    all += 1;
                    seen += usize::from(sees(eye, look, room, world));
                }
                for (i, pose) in poses.iter().enumerate().filter(|(_, p)| p.seat.is_none()) {
                    let body = cut.going[i].body;
                    if (pose.at.y - 1.0..pose.at.y + bulk(body).y + 0.2).contains(&eye.y) && apart(eye.xz(), pose, body) < 0.35 {
                        say(n, t, format!("the camera is in {}", name(i)));
                    }
                    if pose.does != Does::Sit && k % 2 == 0 && !fits(pose, body, world) {
                        say(n, t, format!("{} is in something solid", name(i)));
                    }
                    if let Way::Go { track, pace, from } = &cut.going[i].way
                        && !pace.stops
                        && t > *from
                        && t < shot.seconds - 0.06
                        && pace.after(t - from, track.length()).1 == 0.0
                    {
                        say(n, t, format!("{} is at the end of its way and stops dead", name(i)));
                    }
                    for (j, other) in poses.iter().enumerate().skip(i + 1).filter(|(_, p)| p.seat.is_none()) {
                        if touch((pose, body), (other, cut.going[j].body), 0.0) {
                            say(n, t, format!("{} and {} touch", name(i), name(j)));
                        }
                    }
                }
            }
            if seen * 10 < all * 6 {
                say(n, 0.0, format!("who is watched is seen for {seen} of {all} moments"));
            }
        }
        faults
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind as Solid, Obb};

    const TEXT: &str = r##"{ "id": "t", "hour": 8, "weather": "fog",
        "cast": { "remy": "you", "tess": { "seed": 4 }, "van": { "car": "carter_van" } },
        "shots": [
          { "seconds": 5, "camera": { "from": [0, 2, 12], "to": [0, 6, 12], "watch": "remy", "ease": "both" }, "fade": [1, 0], "short": true,
            "act": [
              { "who": "remy", "path": [[-7, 0], [0, 0]], "speed": 2, "face": 0 },
              { "who": "tess", "at": [3, 0], "face": "remy", "does": "talk" } ],
            "lines": [[0.5, "Tess: You are late."]] },
          { "seconds": 4, "camera": { "follow": "van", "behind": 9, "up": 3 }, "hour": 20,
            "act": [
              { "who": "van", "path": [[0, 30], [0, 70]], "speed": 8, "stops": true },
              { "who": "remy", "in": "van" } ],
            "card": { "text": "ACT ONE", "at": 1, "seconds": 2 }, "sounds": [[0.5, "gull", [4, 5]]] } ] }"##;

    fn film(short: bool) -> Film {
        Film::settle(&Scene::read(TEXT).unwrap(), short, &|_| None).unwrap().unwrap()
    }

    #[test]
    fn a_film_knows_every_second() {
        let (film, world) = (film(false), World::default());
        assert_eq!((film.seconds, film.when(4.9).0, film.when(5.0).0, film.when(99.0)), (9.0, 0, 1, (1, 4.0)));
        let first = film.frame(0.0, &world);
        assert_eq!((first.black, first.line, first.hour, first.weather), (1.0, None, Some(8.0), Some("fog")));
        let later = film.frame(2.5, &world);
        assert_eq!((later.black, later.line, later.eye), (0.0, Some("Tess: You are late."), Vec3::new(0.0, 4.0, 12.0)));
        let card = film.frame(7.0, &world);
        assert_eq!((card.hour, card.card.map(|c| (c.0.text.as_str(), c.1))), (Some(20.0), Some(("ACT ONE", 1.0))));
        let mut poses = vec![];
        film.poses(2.0, &world, &mut poses);
        assert_eq!((poses[0].at, poses[0].velocity.x), (Vec3::new(-3.0, 0.0, 0.0), 2.0));
        assert!((poses[1].yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-3, "Tess looks to the west: {}", poses[1].yaw);
        film.poses(4.9, &world, &mut poses);
        assert!(poses[0].velocity == Vec3::ZERO && poses[0].yaw.abs() < 0.01, "arrived and turned round: {:?}", poses[0]);
        film.poses(6.0, &world, &mut poses);
        assert_eq!(poses[1].seat, Some((2, 0)));
        assert!(poses[0].goes && !poses[1].goes, "the van goes, and who sits in it is taken along");
        let eye = film.frame(6.0, &world).eye;
        assert!((eye.z - (poses[0].at.z - 9.0)).abs() < 0.01 && eye.y > 3.0, "{eye}");
    }

    #[test]
    fn the_short_version_has_only_the_shots_that_say_so() {
        let short = film(true);
        assert_eq!((short.seconds, short.cuts.len()), (5.0, 1));
        let mut scene = Scene::read(TEXT).unwrap();
        scene.shots.iter_mut().for_each(|s| s.short = false);
        assert!(Film::settle(&scene, true, &|_| None).unwrap().is_none());
    }

    #[test]
    fn what_would_look_wrong_is_found() {
        let film = film(false);
        assert_eq!(film.faults(&World::default()), Vec::<String>::new());
        let wall = |x: f32, z: f32, size: Vec3| World::from_boxes(vec![Obb::new(Vec3::new(x, 1.5, z), size, 0.0, 0.0, Solid::Solid)]);
        for (world, says) in [
            (wall(0.0, 12.0, Vec3::splat(3.0)), "camera is in something solid"),
            (wall(-4.0, 0.0, Vec3::new(1.0, 3.0, 1.0)), "remy is in something solid"),
            (wall(0.0, 6.0, Vec3::new(14.0, 9.0, 0.4)), "is seen for"),
            (wall(0.0, 60.0, Vec3::new(3.0, 3.0, 1.0)), "van is in something solid"),
        ] {
            let faults = film.faults(&world);
            assert!(faults.iter().any(|f| f.contains(says)), "{says}: {faults:?}");
        }
    }
}
