//! Eyes for the written script ([`crate::play`]): it tells of everything the army sends - where it sets out and whether the
//! player could see that, when it arrives, where it stands still - finds places to look at something, and measures frame times.

use crate::{collide::World as Solids, export::Tree, look::chance, smoke};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_army::wants::{ArmyVehicle, DepotEvent, Gunship, HuntEvent, SetStars, Soldier, Spotted};
use oc_contract::*;
use oc_platform::time::Instant;
use std::{collections::HashMap, time::Duration};

/// It has arrived, this near.
const HERE: f32 = 45.0;
/// It counts when it stays so long.
const STAYS: f64 = 4.0;
/// Further off nothing can be made out.
const FAR: f32 = 260.0;
/// The width of the picture as the tangent of half its angle, with a bit to spare.
const SIDE: f32 = 1.2;

/// Those that stand or are posted there belong to no hunt.
pub fn in_depot(at: Vec3) -> bool {
    (30.0..130.0).contains(&at.x) && (540.0..645.0).contains(&at.z)
}

/// Could the player see any of it?
pub fn sees(solids: &Solids, view: &View, body: &Body) -> bool {
    let ahead = view.forward.with_y(0.0).normalize_or_zero();
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    let turn = Quat::from_rotation_y(body.yaw);
    let corner = |x: f32, y: f32, z: f32| body.at + turn * (body.half * Vec3::new(x, 0.0, z)) + Vec3::Y * y;
    let (tall, low) = (body.half.y * 1.8, body.half.y);
    [corner(0.0, tall, 0.0), corner(1.0, low, 1.0), corner(-1.0, low, 1.0), corner(1.0, low, -1.0), corner(-1.0, low, -1.0)]
        .into_iter()
        .any(|p| {
            let d = p - view.eye;
            let (deep, far) = (d.dot(ahead), d.length());
            deep > 0.0 && far < FAR && d.dot(side).abs() < deep * SIDE && solids.sweep(view.eye, d / far, far, 0.02) > far - 0.1
        })
}

/// A place on the ground `far` metres from something, with a clear look at it and room for the camera behind; and the yaw there.
/// It is looked for from the front quarter on.
pub fn place_near(solids: &Solids, body: &Body, far: f32) -> Option<(Vec2, f32)> {
    place_from(solids, body, if body.at.y > 6.0 { 0.0 } else { body.at.y }, far, |_| true)
}
/// The same for an animal, which may sit on a garden wall or a garage: then from the street beside it.
pub fn place_by(solids: &Solids, body: &Body, far: f32) -> Option<(Vec2, f32)> {
    let low = || place_from(solids, body, 0.0, far, |_| true);
    place_near(solids, body, far).or_else(|| (0.5..=6.0).contains(&body.at.y).then(low).flatten())
}
/// The same for something that need not stand on the ground, which is this high there; and only where `clear` allows it.
pub fn place_from(solids: &Solids, body: &Body, ground: f32, far: f32, clear: impl Fn(Vec2) -> bool) -> Option<(Vec2, f32)> {
    let to = Vec2::new(body.at.x, body.at.z);
    let mut places = [0.6f32, -0.6, 0.2, 1.1, -1.1, 1.6, -1.6, 2.2, -2.2, 2.8, -2.8].into_iter().map(|turn| {
        let yaw = body.yaw + turn;
        let way = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        (to + Vec2::new(way.x, way.z) * far, way)
    });
    let free = |at: Vec2, way: Vec3| {
        let (feet, _) = solids.slide(at, 0.4, 0.4, 1.9);
        let start = Vec3::new(at.x, ground + 1.6, at.y);
        let target = body.at + Vec3::Y * body.half.y * 1.6;
        let d = target - start;
        feet.distance(at) < 0.05
            && (solids.ground(at, ground + 1.0, 0.1) - ground).abs() < 0.3
            && solids.sweep(start, way, 4.5, 0.3) > 4.4
            && solids.sweep(start - Vec3::Y * 0.8, way, 4.5, 0.6) > 4.4
            && solids.sweep(start, d.normalize(), d.length(), 0.1) > d.length() - 0.5
    };
    places.find(|(at, way)| clear(*at) && free(*at, *way)).map(|(at, way)| (at, (-way.x).atan2(-way.z)))
}

/// Whether somebody stands between `from` and `to`, or right behind `from` where the camera is. Those close to it belong in the picture.
pub fn hidden_by(mut people: impl Iterator<Item = Vec2>, from: Vec2, to: Vec2) -> bool {
    let way = to - from;
    let ahead = way.normalize_or_zero();
    people.any(|p| {
        let d = p - from;
        (-5.0..way.length() - 3.0).contains(&d.dot(ahead)) && d.perp_dot(ahead).abs() < 0.9
    })
}

/// Metres up for each metre away, for one who can look up by `most` radians: a little less than that.
fn steep(most: f32) -> f32 {
    most.tan() * 0.87
}
/// Whether somebody who can look up by `most` radians can look at something from here.
pub fn looks_up(most: f32, head: Vec3, at: Vec3) -> bool {
    at.y - head.y < steep(most) * Vec2::new(at.x - head.x, at.z - head.z).length()
}
/// So far away from something that is so high, and farther where one could not look up at it.
pub fn away_from(most: f32, high: f32, far: f32) -> f32 {
    far.max((high - 1.6) / steep(most) + 0.5)
}

/// Whether the crown of a tree is between two places. Leaves are no solids.
pub fn crowned<'a>(mut trees: impl Iterator<Item = &'a Tree>, from: Vec3, to: Vec3) -> bool {
    let near = |middle: Vec3, wide: f32| {
        let along = (middle - from).dot(to - from) / (to - from).length_squared().max(1e-6);
        (from + (to - from) * along.clamp(0.0, 1.0)).distance_squared(middle) < wide * wide
    };
    trees.any(|t| {
        let height = 4.5 * t.scale;
        let r = |k: i32| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, k);
        // Three clumps, as `add_tree` draws them.
        (0..3).any(|k| {
            let (turn, off) = (t.yaw + k as f32 * 2.2, if k == 0 || t.species == 1 { 0.0 } else { 0.15 });
            let high = 0.66 + 0.07 * (k as f32 - 1.0) * r(k + 5);
            let wide = if t.species == 1 {
                0.12
            } else if k == 0 {
                0.19
            } else {
                0.13 + 0.02 * r(k)
            };
            near(Vec3::new(t.x, 0.1, t.z) + Vec3::new(turn.sin() * off, high, turn.cos() * off) * height, wide * height)
        })
    })
}

/// A place to hide: a low roof above, also a bit to each side, and walls on so many of eight sides.
pub fn hidden(solids: &Solids, at: Vec2, walls: usize) -> bool {
    let eye = Vec3::new(at.x, 1.2, at.y);
    let round = |i: i32| Vec3::new((i as f32 * 0.785).sin(), 0.0, (i as f32 * 0.785).cos());
    let roof = |p: Vec3| solids.sweep(p, Vec3::Y, 9.0, 0.02) < 8.9;
    (solids.ground(at, 1.0, 0.1)).abs() < 0.3
        && roof(eye)
        && (0..8).all(|i| roof(eye + round(i) * 1.5))
        && (0..8).filter(|i| solids.sweep(eye, round(*i), 14.0, 0.02) < 13.9).count() >= walls
}

/// Set a name and the frames run free while their times are written down under it.
#[derive(Resource, Default)]
pub struct Meter {
    pub name: Option<String>,
    /// Milliseconds from one frame to the next, if they shall not run free but keep a pace, as a screen does.
    pub pace: Option<f32>,
    /// Real seconds measured so far.
    pub seconds: f32,
    last: Option<Instant>,
    times: Vec<f32>,
}

fn meter(
    mut meter: ResMut<Meter>,
    mut pace: ResMut<smoke::Pace>,
    mut clock: ResMut<TimeUpdateStrategy>,
    mut usual: Local<Option<TimeUpdateStrategy>>,
) {
    let now = Instant::now();
    if meter.name.is_some() {
        if usual.is_none() {
            *usual = Some(std::mem::replace(&mut *clock, TimeUpdateStrategy::Automatic));
            pace.frame = meter.pace.map(|ms| Duration::from_secs_f32(ms / 1000.0));
            (meter.seconds, meter.last) = (0.0, None);
        }
        if let Some(last) = meter.last.replace(now) {
            let ms = (now - last).as_secs_f32() * 1000.0;
            meter.seconds += ms / 1000.0;
            meter.times.push(ms);
        }
    } else if let Some(before) = usual.take() {
        (pace.frame, *clock) = (Some(smoke::FRAME), before);
    }
}
/// A frame that took longer than this has missed its turn: whoever sleeps wakes up a little later now and then.
fn late(pace: f32) -> f32 {
    pace * 1.1
}
impl Meter {
    /// How long the frame before this one took, in ms, if that is much too long.
    pub fn slow(&self) -> Option<f32> {
        self.times.get(5..)?.last().copied().filter(|ms| *ms > self.pace.map_or(16.0, late))
    }
    pub fn latest(&self) -> f32 {
        self.times.last().copied().unwrap_or(0.0)
    }
    /// Ends the measuring, and what came out.
    pub fn stop(&mut self) -> String {
        let name = self.name.take().unwrap_or_default();
        let mut all = std::mem::take(&mut self.times);
        // The first frames still belong to the slow pace.
        all.drain(..all.len().min(5));
        all.sort_by(f32::total_cmp);
        let at = |part: f32| all.get(((all.len() as f32 * part) as usize).min(all.len().saturating_sub(1))).copied().unwrap_or(0.0);
        let mean = all.iter().sum::<f32>() / all.len().max(1) as f32;
        let slow = all.iter().filter(|ms| **ms > 16.7).count();
        let (half, most, worst) = (at(0.5), at(0.95), at(1.0));
        let kept = self.pace.take().map_or(String::new(), |ms| {
            format!(", {} too late for one every {ms:.2} ms", all.iter().filter(|took| **took > late(ms)).count())
        });
        format!(
            "FRAMES {name}: {} frames, mean {mean:.2} ms, median {half:.2}, p95 {most:.2}, p99 {:.2}, worst {worst:.2}; {slow} over 16.7 ms{kept}",
            all.len(),
            at(0.99)
        )
    }
}

/// What is known of one of theirs.
struct Known {
    name: String,
    since: f64,
    last: Vec3,
    /// Since when it is near, and whether that was told: a script that jumps to it and away again is no arrival.
    near: Option<f64>,
    here: bool,
    still: f64,
    told: bool,
    sight: bool,
    /// It was in a wall at the last look.
    walled: bool,
}

type Rolling<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle), With<ArmyVehicle>>;

fn watch(
    (clock, view, wanted): (Res<Clock>, Res<View>, Res<Wanted>),
    game: Option<Res<crate::game::Game>>,
    player: Query<&Body, With<Player>>,
    (cars, traffic): (Rolling, Query<(Entity, &Body, &Vehicle)>),
    ships: Query<(Entity, &Body, &Gunship)>,
    soldiers: Query<(&Body, Has<Dead>, Has<Seated>), With<Soldier>>,
    (mut hunts, mut depots, mut stars, mut spotted): (
        MessageReader<HuntEvent>,
        MessageReader<DepotEvent>,
        MessageReader<SetStars>,
        MessageReader<Spotted>,
    ),
    (mut known, mut began, mut tick, mut told): (Local<HashMap<Entity, Known>>, Local<f64>, Local<f64>, Local<f64>),
) {
    let (Some(game), Ok(me)) = (game, player.single()) else { return };
    let now = clock.seconds;
    let say = |text: String| {
        crate::long::told();
        println!("{now:7.1}  ARMY {text}");
    };
    for e in hunts.read() {
        if *e == HuntEvent::Began {
            *began = now;
        }
        say(format!("hunt {e:?}, {} stars", wanted.stars));
    }
    for s in spotted.read() {
        if now - *told > 4.0 {
            *told = now;
            say(format!("sees the player at {:.0} from {:.0}, {:.0} m", s.at, s.from, s.from.distance(s.at)));
        }
    }
    for e in depots.read() {
        say(format!("depot {e:?}"));
    }
    for s in stars.read() {
        say(format!("asks for {} stars", s.stars));
    }
    let all = cars
        .iter()
        .map(|(e, b, v)| (e, *b, v.model.clone(), v.seats.iter().flatten().count()))
        .filter(|(_, b, ..)| !in_depot(b.at))
        .chain(ships.iter().map(|(e, b, g)| (e, *b, if g.wreck { "army_heli wreck" } else { "army_heli" }.to_string(), 1)))
        .collect::<Vec<_>>();
    let tell = now - *tick > 5.0;
    if tell {
        *tick = now;
    }
    for (e, body, name, crew) in &all {
        let far = body.at.distance(me.at);
        let sight = sees(&game.solids, &view, body);
        let k = known.entry(*e).or_insert_with(|| {
            say(format!(
                "{name} sets out {:.0} s into the hunt at {:.0}, {far:.0} m off{}",
                now - *began,
                body.at,
                if sight { ", IN SIGHT" } else { "" }
            ));
            Known { name: name.clone(), since: now, last: body.at, near: None, here: false, still: now, told: false, sight, walled: false }
        });
        k.near = if far < HERE { k.near.or(Some(now)) } else { None };
        if let Some(came) = k.near.filter(|t| !k.here && now - t > STAYS) {
            k.here = true;
            say(format!("{name} was here {:.0} s into the hunt, {:.0} s after it set out", came - *began, came - k.since));
        }
        let moves = body.velocity.length() > 0.5;
        if moves {
            if k.told {
                say(format!("{name} goes on after {:.0} s", now - k.still));
            }
            (k.still, k.told) = (now, false);
        } else if now - k.still > 6.0 && !k.told {
            k.told = true;
            let near = traffic.iter().filter(|c| c.0 != *e && c.1.at.distance(body.at) < 11.0).map(|(_, b, v)| {
                let to = Quat::from_rotation_y(-body.yaw) * (b.at - body.at);
                format!("{} {:.0} m ahead {:.0} m left", v.model, to.z, to.x)
            });
            say(format!("{name} STANDS at {:.0}, {far:.0} m off, {crew} aboard; {}", body.at, near.collect::<Vec<_>>().join(", ")));
        }
        (k.last, k.sight) = (body.at, sight);
        // The same measure as the headless run has for every car.
        let (at, ahead) = (Vec2::new(body.at.x, body.at.z), Vec2::new(body.yaw.sin(), body.yaw.cos()));
        let half = Vec2::new(body.half.x, body.half.z) - 0.25;
        let wall = if ships.contains(*e) { None } else { game.solids.rect_contact(at, ahead, half, body.at.y + 0.5, body.at.y + 1.2) };
        if let Some(c) = wall.filter(|_| !k.walled) {
            say(format!("{name} IN A WALL at {:.1}, {:.2} m deep at {:.1}", body.at, c.depth, c.point));
        }
        k.walled = wall.is_some();
        if tell {
            say(format!(
                "{name} at {:.0}, {far:.0} m, {:.1} m/s, {crew} aboard{}",
                body.at,
                body.velocity.length(),
                if sight { ", seen" } else { "" }
            ));
        }
    }
    known.retain(|e, k| {
        let there = all.iter().any(|a| a.0 == *e);
        if !there {
            say(format!(
                "{} is gone at {:.0}, {:.0} m off{}",
                k.name,
                k.last,
                k.last.distance(me.at),
                if k.sight { ", IN SIGHT" } else { "" }
            ));
        }
        there
    });
    if tell && !all.is_empty() {
        let foot = soldiers.iter().filter(|s| !s.1 && !s.2 && !in_depot(s.0.at));
        let near = foot.clone().map(|s| s.0.at.distance(me.at)).fold(999.0, f32::min);
        let dead = soldiers.iter().filter(|s| s.1).count();
        say(format!(
            "soldiers on foot {}, nearest {near:.0} m, {dead} dead; stars {} cooling {:.2}",
            foot.count(),
            wanted.stars,
            wanted.cooling
        ));
    }
}

pub struct WatchPlugin;
impl Plugin for WatchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Meter>().add_systems(Last, (meter, watch));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb};

    #[test]
    fn frames_that_missed_their_turn_are_counted_only_when_there_is_a_pace() {
        // The first five do not count.
        let times = [vec![99.0; 5], vec![16.8; 97], vec![19.0; 3]].concat();
        let mut meter = Meter { name: Some("street".into()), pace: Some(1000.0 / 60.0), times, ..Default::default() };
        assert_eq!(meter.slow(), Some(19.0));
        meter.times.push(17.0);
        assert_eq!(meter.slow(), None, "in time");
        assert!(meter.stop().ends_with("; 101 over 16.7 ms, 3 too late for one every 16.67 ms"));
        (meter.name, meter.times) = (Some("free".into()), vec![17.0; 10]);
        assert_eq!(meter.slow(), Some(17.0));
        assert!(meter.stop().ends_with("; 5 over 16.7 ms"), "the pace was for the one before");
    }

    #[test]
    fn a_place_near_somebody_high_up_is_on_the_ground_and_not_in_a_car() {
        // A bin with somebody on its lid.
        let bin = Obb::new(Vec3::Y * 0.45, Vec3::new(0.6, 0.9, 0.6), 0.0, 0.0, Kind::Solid);
        let solids = Solids::from_boxes(vec![bin]);
        let body = Body { at: Vec3::Y * 0.95, half: Vec3::splat(0.2), ..Body::default() };
        assert!(place_near(&solids, &body, 4.0).is_none() && place_by(&solids, &body, 4.0).is_some());
        let (at, yaw) = place_from(&solids, &body, 0.0, 4.0, |_| true).unwrap();
        assert!((at.length() - 4.0).abs() < 0.01 && Vec2::new(yaw.sin(), yaw.cos()).dot(-at) > 3.9);
        let (other, _) = place_from(&solids, &body, 0.0, 4.0, |p| p.distance(at) > 2.0).unwrap();
        assert!(other.distance(at) > 2.0);
    }
    #[test]
    fn whoever_stands_in_the_way_hides_it_but_not_whoever_works_at_it() {
        let hidden = |x: f32, z: f32| hidden_by([Vec2::new(x, z)].into_iter(), Vec2::ZERO, Vec2::new(0.0, 10.0));
        assert!(hidden(0.3, 4.0) && hidden(-0.5, -3.0));
        assert!(!hidden(0.0, 8.5) && !hidden(1.5, 4.0) && !hidden(0.0, -7.0));
    }
    #[test]
    fn a_bird_on_a_crown_is_seen_from_some_sides_and_not_from_others() {
        let tree = Tree { x: 0.0, z: 0.0, scale: 2.0, yaw: 0.7, species: 0, crown: 0 };
        for bird in oc_birds::places::crown(&tree) {
            let eyes = (0..16).map(|i| Vec3::new((i as f32 * 0.393).sin() * 12.0, 1.6, (i as f32 * 0.393).cos() * 12.0));
            let hidden = eyes.filter(|eye| crowned([tree].iter(), *eye, bird)).count();
            assert!((3..14).contains(&hidden), "{bird} is hidden from {hidden} of 16 sides");
        }
    }
    #[test]
    fn what_is_high_up_is_looked_at_from_farther_away() {
        let mut eye = crate::game::Game::new(Default::default()).eye;
        for phone in [false, true] {
            eye.hold_phone(phone);
            eye.turn(Vec2::Y * 9.0, false, false, 0.1);
            let (most, head) = (eye.most_up(), Vec3::Y * 1.6);
            for (high, far) in [(0.5, 8.0), (4.0, 8.0), (8.5, 8.5), (12.0, 10.0), (100.0, 10.0)] {
                let off = away_from(most, high, far);
                let at = Vec3::new(0.0, high, off);
                assert!(off >= far && looks_up(most, head, at) && (high - 1.6) / off < (-eye.pitch).tan(), "{high} m up from {off} m");
            }
            // Only the phone looks up at what sits so high and so near.
            assert_eq!(looks_up(most, head, Vec3::new(0.0, 8.5, 8.5)), phone);
        }
    }
    #[test]
    fn a_wall_hides_a_lorry_and_the_watcher_stands_where_it_sees_it() {
        let lorry = Body { at: Vec3::new(0.0, 0.0, 60.0), half: Vec3::new(1.25, 1.5, 3.6), ..default() };
        let view = View { eye: Vec3::Y * 2.0, forward: Vec3::Z };
        let mut solids = Solids::default();
        assert!(sees(&solids, &view, &lorry));
        assert!(!sees(&solids, &View { forward: -Vec3::Z, ..view }, &lorry));
        solids.put(1, Obb::new(Vec3::new(0.0, 5.0, 45.0), Vec3::new(40.0, 10.0, 1.0), 0.0, 0.0, Kind::Solid));
        assert!(!sees(&solids, &view, &lorry));
        let (at, yaw) = place_near(&solids, &lorry, 14.0).unwrap();
        let near = View { eye: Vec3::new(at.x, 2.0, at.y), forward: Vec3::new(yaw.sin(), 0.0, yaw.cos()) };
        assert!(sees(&solids, &near, &lorry) && (at.distance(Vec2::new(0.0, 60.0)) - 14.0).abs() < 0.01);
    }
}
