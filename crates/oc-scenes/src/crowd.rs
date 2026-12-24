//! Traffic and passers-by of a sequence's own. They keep to lanes and pavements, and clear of the cast, of the camera, of what it
//! looks at and of each other for the whole shot, or they are not there.

use crate::{
    Dice,
    film::{Body, Cut, Going, Pose, Who, apart, fits, touch},
    scene::{CROWD, Does},
    track::{Pace, Track},
};
use glam::{Vec2, Vec3, Vec3Swizzles};
use oc_city::{collide::World, graph::read_lanes};
use oc_platform::fs;
use serde::Deserialize;
use std::path::Path;

/// Every crowd is the same each time its sequence is seen.
pub const SEED: u64 = 0x5ce9e;

/// Where cars and people go.
#[derive(Clone, Debug, Default)]
pub struct Streets {
    /// The way of each lane between two junctions, and its limit.
    pub lanes: Vec<(Track, f32)>,
    /// The middle of each pavement, and half of the width to walk on.
    pub walks: Vec<(Track, f32)>,
}

#[derive(Deserialize)]
struct Walk {
    width: f32,
    points: Vec<[f32; 2]>,
}
#[derive(Deserialize)]
struct Walks {
    sidewalks: Vec<Walk>,
}

fn flat(points: impl IntoIterator<Item = Vec2>) -> Track {
    Track::straight(&points.into_iter().map(|p| Vec3::new(p.x, 0.0, p.y)).collect::<Vec<_>>())
}

impl Streets {
    pub fn read(folder: &Path) -> Result<Streets, String> {
        let lanes = read_lanes(folder)?.into_iter().filter(|l| !l.turn).map(|l| (flat(l.path), l.limit)).collect();
        let text = fs::read(folder.join("graph.json")).map_err(|e| e.to_string())?;
        let walks: Walks = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
        let walks = walks.sidewalks.into_iter().map(|w| (flat(w.points.into_iter().map(Vec2::from)), (w.width / 2.0 - 0.45).max(0.0)));
        Ok(Streets { lanes, walks: walks.collect() })
    }
}

/// A moment of the shot that newcomers have to respect.
struct Moment {
    t: f32,
    eye: Vec3,
    look: Vec3,
    poses: Vec<(Pose, Body)>,
}

/// How far ahead of the camera passers-by are worth it, metres, and from how high up.
const CARS_SEEN: f32 = 170.0;
const PEOPLE_SEEN: f32 = 75.0;
/// Cars of one lane start this far apart, and stand like this at its end.
const APART: f32 = 15.0;
const QUEUE: f32 = 7.0;
/// Nobody brushes the lens; and nobody on foot comes nearer than this, if half of the crowd finds room elsewhere.
const LENS: f32 = 2.0;
const NEAR: f32 = 6.5;
/// How many places are tried for each.
const TRIES: usize = 8;

/// Nobody races through a picture.
fn cruise(limit: f32) -> f32 {
    limit.min(14.0) * 0.72
}

fn seen(moments: &[Moment], cos: f32, p: Vec3, far: f32) -> bool {
    moments.iter().step_by(moments.len().div_ceil(5)).any(|m| {
        let to = p - m.eye;
        let away = to.length();
        away < far && away > 4.0 && to.dot((m.look - m.eye).normalize_or_zero()) > cos * away
    })
}

/// Is this one in nobody's way, all through the shot, and never nearer to the camera than `near`? Posts and trees are thin, so for
/// them it is asked more often.
fn clear(going: &Going, near: f32, moments: &[Moment], world: &World) -> bool {
    let alone = std::slice::from_ref(going);
    moments.iter().all(|m| {
        let pose = going.pose(alone, m.t, world);
        let tall = if going.body == Body::Person { 2.0 } else { 1.9 };
        let hides = |p: Vec3, air: f32| p.y < pose.at.y + tall && apart(p.xz(), &pose, going.body) < air;
        // Nor does anybody step between the camera and what it looks at.
        !hides(m.eye, near)
            && !(1..8).any(|k| hides(m.eye.lerp(m.look, k as f32 / 8.0), 0.25))
            && !m.poses.iter().any(|(other, body)| touch((&pose, going.body), (other, *body), 0.35))
    }) && (0..=moments.len() * 5).step_by(2).all(|k| fits(&going.pose(alone, k as f32 * 0.05, world), going.body, world))
}

/// Fills the shot. The same seed, the same people.
pub fn fill(cut: &mut Cut, number: usize, seed: u64, streets: &Streets, world: &World) {
    let [cars, people] = cut.shot.crowd;
    if cars + people == 0 {
        return;
    }
    let seconds = cut.shot.seconds;
    let mut poses = vec![];
    let mut moments: Vec<Moment> = (0..=(seconds * 4.0) as usize)
        .map(|k| {
            let t = k as f32 * 0.25;
            cut.poses(t, world, &mut poses);
            let (eye, look) = cut.camera(t, world);
            let there = poses.iter().zip(&cut.going).filter(|(p, _)| p.seat.is_none()).map(|(p, g)| (*p, g.body)).collect();
            Moment { t, eye, look, poses: there }
        })
        .collect();
    // Half of the wide picture's angle, and a little more for those who walk into it.
    let lens = cut.shot.camera.lens.unwrap_or(45.0).max(cut.shot.camera.lens_to.unwrap_or(0.0)).to_radians();
    let cos = ((lens / 2.0).tan() * 1.78).atan().min(1.35).cos() - 0.03;
    let mut dice = Dice(seed ^ ((number as u64) << 32));
    let mut add = |going: Going, near: f32, moments: &mut Vec<Moment>| {
        if !clear(&going, near, moments, world) {
            return false;
        }
        for m in moments {
            let pose = going.pose(std::slice::from_ref(&going), m.t, world);
            m.poses.push((pose, going.body));
        }
        cut.going.push(going);
        true
    };
    // Another of the same few in each shot, so that nobody notices.
    let car = |n: usize| Who::Extra((n + number * 5) % CROWD[0]);
    let person = |n: usize| Who::Extra(CROWD[0] + (n + number * 11) % CROWD[1]);

    let mut places: Vec<(usize, f32)> = vec![];
    for (i, (track, _)) in streets.lanes.iter().enumerate().filter(|_| cars > 0) {
        let steps = (track.length() / 7.0) as usize;
        places.extend((0..steps).map(|k| (i, k as f32 * 7.0)).filter(|(_, s)| seen(&moments, cos, track.at(*s), CARS_SEEN)));
    }
    // They are in the picture halfway through the shot, and most of them come from outside it.
    let mut chosen: Vec<(usize, f32)> = vec![];
    for _ in 0..cars * TRIES {
        if places.is_empty() || chosen.len() == cars {
            break;
        }
        let (lane, s) = places.swap_remove(dice.roll() as usize % places.len());
        let s = s + dice.between(0.0, 5.0) - cruise(streets.lanes[lane].1) * seconds / 2.0;
        if s > 0.0 && chosen.iter().all(|c| c.0 != lane || (c.1 - s).abs() > APART) {
            chosen.push((lane, s));
        }
    }
    // The first of a lane first: whoever follows stops behind.
    chosen.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let (mut n, mut lane, mut rank) = (0, usize::MAX, 0.0);
    for (i, s) in chosen {
        if lane != i {
            (lane, rank) = (i, 0.0);
        }
        let (track, limit) = &streets.lanes[i];
        let end = track.length() - 3.0 - QUEUE * rank;
        if end - s < 1.0 {
            continue;
        }
        let steps = ((end - s) / 4.0).ceil().max(1.0);
        let way: Vec<Vec3> = (0..=steps as usize).map(|k| track.at(s + (end - s) * k as f32 / steps)).collect();
        let pace = Pace { speed: cruise(*limit), starts: false, stops: true };
        if add(Going::passer(car(n), Body::Car, Track::straight(&way), pace, 0.0), LENS, &mut moments) {
            n += 1;
            rank += 1.0;
        }
    }

    let mut places: Vec<(usize, f32)> = vec![];
    for (i, (track, _)) in streets.walks.iter().enumerate().filter(|_| people > 0) {
        let steps = (track.length() / 4.0) as usize;
        places.extend((0..steps).map(|k| (i, k as f32 * 4.0)).filter(|(_, s)| seen(&moments, cos, track.at(*s), PEOPLE_SEEN)));
    }
    let half = (cars + people).div_ceil(2).saturating_sub(n).clamp(people.div_ceil(2), people);
    n = 0;
    let all = places.clone();
    for k in 0..people * TRIES * 2 {
        if k == people * TRIES {
            places.clone_from(&all);
        }
        let (near, enough) = if k < people * TRIES { (NEAR, people) } else { (LENS, half) };
        if places.is_empty() || n >= enough {
            continue;
        }
        let (walk, s) = places.swap_remove(dice.roll() as usize % places.len());
        let (track, wide) = &streets.walks[walk];
        let (s, off) = (s + dice.between(0.0, 3.0), dice.between(-wide, *wide));
        let side = |s: f32| {
            let way = track.way(s, 0.5);
            track.at(s) + Vec3::new(-way.z, 0.0, way.x) * off
        };
        let going = if dice.unit() < 0.2 {
            let does = if dice.unit() < 0.5 { Does::Phone } else { Does::Nothing };
            let pace = Pace { speed: 1.0, starts: false, stops: true };
            let yaw = dice.between(-3.1, 3.1);
            Going::passer(person(n), Body::Person, Track::straight(&[side(s)]), pace, 0.0).doing(does, Some(yaw))
        } else {
            let speed = dice.between(1.1, 1.6);
            let far = speed * (seconds + 1.0) * if dice.unit() < 0.5 { 1.0 } else { -1.0 };
            if s < far.abs() / 2.0 || s + far.abs() / 2.0 > track.length() {
                continue;
            }
            let way: Vec<Vec3> = (0..=4).map(|k| side(s + far * (k as f32 / 4.0 - 0.5))).collect();
            Going::passer(person(n), Body::Person, Track::straight(&way), Pace { speed, starts: false, stops: true }, 0.0)
        };
        n += usize::from(add(going, near, &mut moments));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{film::Film, scene::Scene};

    fn streets() -> Streets {
        let line = |a: [f32; 2], b: [f32; 2]| flat([Vec2::from(a), Vec2::from(b)]);
        Streets {
            lanes: vec![(line([-80.0, 2.0], [80.0, 2.0]), 13.0), (line([80.0, -2.0], [-80.0, -2.0]), 13.0)],
            walks: vec![(line([-80.0, 7.0], [80.0, 7.0]), 1.0), (line([-80.0, -7.0], [80.0, -7.0]), 1.0)],
        }
    }
    fn film() -> Film {
        let scene = Scene::read(
            r##"{ "id": "t", "cast": { "remy": "you", "van": { "car": "carter_van" } }, "shots": [{ "seconds": 6, "crowd": [8, 20],
                "camera": { "from": [0, 1.7, 14], "watch": "remy", "lens": 60 },
                "act": [{ "who": "remy", "path": [[-3, 7], [4, 7]] }, { "who": "van", "at": [20, 2], "face": 90 }] }] }"##,
        );
        Film::settle(&scene.unwrap(), false, &|_| None).unwrap().unwrap()
    }

    #[test]
    fn a_street_fills_and_nobody_is_in_the_way() {
        let (mut film, world, streets) = (film(), World::default(), streets());
        fill(&mut film.cuts[0], 0, 7, &streets, &world);
        let count = |body: Body| film.cuts[0].going.iter().filter(|g| g.body == body).count();
        assert!(count(Body::Person) > 4 && count(Body::Car) > 1, "{} people, {} cars", count(Body::Person), count(Body::Car));
        assert_eq!(film.faults(&world), Vec::<String>::new());
        let mut whos: Vec<Who> = film.cuts[0].going.iter().map(|g| g.who).collect();
        let all = whos.len();
        whos.dedup();
        assert!(whos.iter().enumerate().all(|(i, w)| !whos[..i].contains(w)) && whos.len() == all, "everybody is there once");
    }

    #[test]
    fn nobody_on_foot_comes_close_to_the_camera() {
        let (mut film, world, streets) = (film(), World::default(), streets());
        film.cuts[0].shot.crowd = [0, 6];
        fill(&mut film.cuts[0], 0, 7, &streets, &world);
        assert!(film.cuts[0].going.len() > 4, "they are there");
        let (cut, mut poses) = (&film.cuts[0], vec![]);
        for t in 0..=6 {
            cut.poses(t as f32, &world, &mut poses);
            let eye = cut.camera(t as f32, &world).0;
            for (pose, going) in poses.iter().zip(&cut.going).filter(|(_, g)| matches!(g.who, Who::Extra(_)) && g.body == Body::Person) {
                let away = pose.at.xz().distance(eye.xz());
                assert!(away > NEAR, "{:?} is {away} m from the camera at {t} s", going.who);
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_crowd() {
        let (world, streets) = (World::default(), streets());
        let crowd = |seed: u64| {
            let (mut film, mut poses) = (film(), vec![]);
            fill(&mut film.cuts[0], 0, seed, &streets, &world);
            film.poses(3.0, &world, &mut poses);
            poses
        };
        assert_eq!(crowd(7), crowd(7));
        assert_ne!(crowd(7), crowd(8));
    }
}
