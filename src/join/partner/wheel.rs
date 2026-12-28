//! A friend at the wheel: they drive the player to the mark on the map or just around, away from the police without a look at the
//! lights, come after in a car of their own when there is no room, and wait with the engine on until they are asked to come.
//!
//! Cost: one way through the streets every other second while they come after somebody, otherwise one now and then.

use super::*;
use oc_missions::{
    drive::{Block, Driver, Feet, Pose, kerb, pull_in},
    map::{Map, Spot, forward, heading, left},
    plugin::Desk as Streets,
    wants::StopLines,
};

/// Below what one does at a place, above whatever a car says by itself.
const RIDE_RANK: u8 = 22;
/// A car farther off than this from the player stands still, so they catch up before.
const FAR: f32 = 105.0;
/// How near a car the player stands who can get in.
const DOOR: f32 = 1.4;
/// Metres of street a friend looks ahead when they drive just around.
const AROUND: f32 = 700.0;

/// What the friend has to do with a car whose driver they are or are to be.
pub(super) struct Wheel {
    pub car: Entity,
    /// They took it because there was no room beside the player.
    pub own: bool,
    /// The player wants to be fetched.
    pub fetch: bool,
    /// They came where the player wanted them, and stay at the wheel until the player gets in.
    pub came: bool,
    /// They get out as soon as it stands, and somebody else drives.
    pub over: bool,
    pub since: f64,
    /// The player asked them to stop here, or they are where they were to go.
    stands: bool,
    driver: Driver,
    /// Where the line goes, and what for.
    goal: Goal,
    planned: f64,
    limit: f32,
    lost: f32,
    /// Seconds it has stood.
    still: f32,
    /// So long they back out of where they got stuck.
    back: f32,
    /// A mark on the map they have been to.
    been: Option<Vec2>,
    /// They sound the horn until then.
    honks: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Goal {
    #[default]
    None,
    /// To a mark, and stop at the kerb.
    Mark(Vec2),
    /// Anywhere along the streets.
    Around,
    /// The next place at the kerb.
    Kerb,
    /// To the player on foot, and stop.
    Fetch(Vec2),
    /// After the player's car.
    After,
}
impl Wheel {
    pub fn new(car: Entity, own: bool, now: f64) -> Wheel {
        Wheel {
            car,
            own,
            fetch: false,
            came: false,
            over: false,
            since: now,
            stands: false,
            driver: default(),
            goal: default(),
            planned: 0.0,
            limit: 13.0,
            lost: 0.0,
            still: 0.0,
            back: 0.0,
            been: None,
            honks: 0.0,
        }
    }
    fn takes(&mut self, goal: Goal, mut line: Vec<Vec2>, at: Vec2, now: f64) {
        if line.len() < 2 {
            line.insert(0, at);
        }
        (self.driver, self.goal, self.planned) = (Driver::new(line), goal, now);
    }
}

/// The way there in metres and points, and the place at its end. Where the street goes the wrong way they turn round in it, and they
/// stop on the other side when that saves a trip round the block.
fn way(map: &Map, at: Vec2, yaw: f32, to: Vec2, there: Option<f32>) -> Option<(Vec<Vec2>, Spot, Spot)> {
    const TURNS: f32 = 150.0;
    const ACROSS: f32 = 60.0;
    let long = |line: &[Vec2]| line.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>();
    let try_it = |a: Option<Spot>, b: Option<Spot>, more: f32| {
        let (a, b) = (a?, b?);
        let line = map.road(a, b)?;
        Some((long(&line) + more, line, a, b))
    };
    let (a, b) = (map.nearest_lane(at, Some(yaw)), map.nearest_lane(to, there));
    let mut best = try_it(a, b, 0.0);
    if best.as_ref().is_none_or(|w| w.0 > 120.0 + 1.6 * at.distance(to)) {
        let back = map.nearest_lane(at, Some(yaw + std::f32::consts::PI)).filter(|s| s.off < 12.0);
        let across = b.and_then(|b| map.nearest_lane(to, Some(heading(-b.way)))).filter(|s| s.off < 25.0);
        for w in [try_it(back, b, TURNS), try_it(a, across, ACROSS), try_it(back, across, TURNS + ACROSS)].into_iter().flatten() {
            if best.as_ref().is_none_or(|b| w.0 < b.0) {
                best = Some(w);
            }
        }
    }
    best.map(|(_, line, a, b)| (line, a, b))
}

/// How fast somebody comes after a car that is `off` metres of road ahead and does `speed`.
fn after(speed: f32, off: f32) -> f32 {
    (speed + (off - 16.0) * 0.35).clamp(0.0, 34.0)
}

type Metal<'w, 's> =
    Query<'w, 's, (Entity, &'static Body, &'static mut Vehicle, &'static mut Pedals, Has<OffRoad>), (Without<Player>, Without<Person>)>;
type Feets<'w, 's> = Query<'w, 's, (Entity, &'static Body, Has<Dead>), (With<Person>, Without<Seated>)>;

/// Metres to where a car that comes from the side will be in the way, if both go on as they do.
fn crossing(pose: Pose, half: Vec3, at: Vec2, velocity: Vec2, wide: f32) -> Option<f32> {
    let way = forward(pose.yaw);
    if pose.speed < 3.0 || velocity.perp_dot(way).abs() < 2.0 {
        return None;
    }
    (1..=10).map(|i| i as f32 * 0.25).find_map(|t| {
        let to = at + velocity * t - (pose.at + way * pose.speed * t);
        let meets = to.dot(way).abs() < half.z + wide && to.perp_dot(way).abs() < half.x + 2.4;
        // To stop before it, not in it.
        meets.then(|| ((at + velocity * t - pose.at).dot(way) - half.z - wide - 1.5).max(0.0))
    })
}

/// The free metres before the bumper, and the car that ends them.
fn gap(me: Entity, pose: Pose, half: Vec3, driver: &Driver, cars: &Metal, feet: &Feets) -> (f32, Option<Block>) {
    let (way, passes) = (forward(pose.yaw), driver.passes());
    let mut best = (99.0f32, None);
    let mut see = |at: Vec2, wide: f32, long: f32, manned: Option<bool>, sure: bool| {
        let to = at - pose.at;
        let along = to.dot(way);
        if passes.is_some_and(|p| p.distance(at) < 1.0) || !(0.0..45.0).contains(&along) {
            return;
        }
        let free = along - half.z - long;
        // In a bend the nose points at those who wait beside the way.
        let clear = driver.beside(at).is_some_and(|(off, _)| off > 1.5 + wide);
        if (to - way * along).length() < 1.1 + wide && free < best.0 && (sure || free < 1.0 || !clear) {
            best = (free, manned.map(|manned| Block { at, half: wide, manned }));
        }
    };
    for (e, b, v, ..) in cars {
        if e != me && b.at.distance_squared(Vec3::new(pose.at.x, b.at.y, pose.at.y)) < 50.0 * 50.0 {
            let across = forward(b.yaw).perp_dot(way).abs();
            let wide = b.half.x + (b.half.z - b.half.x) * across;
            see(flat(b.at), wide, b.half.z.min(1.8), Some(v.seats[0].is_some()), false);
        }
    }
    let nears = cars.iter().filter(|c| c.0 != me && flat(c.1.at).distance(pose.at) < 70.0);
    let across = nears.filter_map(|c| crossing(pose, half, flat(c.1.at), flat(c.1.velocity), c.1.half.x)).min_by(f32::total_cmp);
    for (_, b, dead) in feet {
        if !dead {
            see(flat(b.at), b.half.x, 0.4, None, false);
        }
    }
    if let Some(free) = across.filter(|a| *a < best.0) {
        best = (free, None);
    }
    best
}

/// The place at the kerb, or in the lane where a car stands at the kerb already.
fn ends(line: &mut Vec<Vec2>, me: Entity, b: Spot, cars: &Metal) {
    let place = kerb(b.at, b.way);
    let near = |p: Vec2| (-11.0..6.5).contains(&(p - place).dot(b.way)) && (p - place).perp_dot(b.way).abs() < 1.6;
    if !cars.iter().any(|c| c.0 != me && near(flat(c.1.at))) {
        pull_in(line, place);
    }
}

/// The seat at hand for somebody who stands here: beside the driver from the right, behind them from the left, or any that is free.
fn seat_at_hand(v: &Vehicle, body: &Body, at: Vec2) -> Option<u8> {
    let side = (at - flat(body.at)).dot(left(forward(body.yaw)));
    let first = crate::passenger::seat_from(side, facts::of(&v.model).seats.len()).unwrap_or(1);
    free_seat(v, false, first)
}

#[derive(SystemParam)]
pub(super) struct Told<'w> {
    say: MessageWriter<'w, Say>,
    get_in: MessageWriter<'w, GetIn>,
    teleport: MessageWriter<'w, Teleport>,
}

pub(super) fn drives(
    mut p: ResMut<Partner>,
    (town, clock, view, wanted, streets): (Res<Town>, Res<Clock>, Res<View>, Res<Wanted>, Res<Streets>),
    (lines, marker): (Res<StopLines>, Res<oc_hud::wants::Marker>),
    (mut pressed, mut prompt, menu): (ResMut<Pressed>, ResMut<Prompt>, Res<Menu>),
    player: Query<(Entity, &Body, Option<&Seated>, Has<Dead>, Has<Entering>), With<Player>>,
    friend: Query<(&Seated, Has<Dead>), Without<Player>>,
    mut cars: Metal,
    feet: Feets,
    mut told: Told,
) {
    let Ok((me, my, my_seat, dead, enters)) = player.single() else { return };
    let better = p.now.as_ref().map_or(0.0, |n| p.bonds[n.friend].points.max(0) as f32 * 0.002);
    let devil = p.now.as_ref().is_some_and(|n| FRIENDS[n.friend].gift == Gift::Drives);
    let Some(n) = &mut p.now else { return };
    let (who, name, fights) = (n.friend, FRIENDS[n.friend].name, n.foe.is_some());
    let (order, down) = (n.order, n.down.is_some());
    let Some(w) = &mut n.wheel else { return };
    let now = clock.seconds;
    let aboard = my_seat.is_some_and(|s| s.car == w.car);
    let theirs = |v: &Vehicle| v.seats[0] == Some(me);
    let gone = cars.get(w.car).map_or(true, |c| c.2.shape <= 0.0 || c.2.on_fire || theirs(c.2) && now - w.since > 4.0);
    if gone || down {
        n.wheel = None;
        return;
    }
    if !friend.get(n.who).is_ok_and(|(s, dead)| s.car == w.car && s.seat == 0 && !dead) {
        return;
    }
    let Ok((_, body, vehicle, _, _)) = cars.get(w.car) else { return };
    let speed = body.velocity.dot(Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()));
    let pose = Pose { at: flat(body.at), yaw: body.yaw, speed };
    let (half, yaw, mine) = (body.half, body.yaw, flat(my.at));
    let far = pose.at.distance(mine);

    // ---- the key
    let free = !dead && !enters && !w.over && menu.owner.is_empty() && pressed.focus == Focus::Game;
    if aboard && free {
        let line = if w.stands { "E  DRIVE ON" } else { "E  STOP HERE" };
        prompt.offer(RIDE_RANK, line);
        if pressed.takes(Action::Interact, &prompt, line) {
            w.stands = !w.stands;
            w.goal = Goal::None;
            // On from a mark they are at means anywhere else.
            w.been = marker.0.filter(|m| m.distance(pose.at) < 40.0).or(w.been);
            say(&mut told.say, who, if w.stands { "I'll pull over." } else { "Off we go." });
        }
    } else if my_seat.is_none() && free && speed.abs() < 0.8 && (body.at.y - my.at.y).abs() < 1.5 {
        let plan = Plan { at: pose.at, yaw, half: Vec2::new(half.x, half.z) };
        let near = (plan.local(mine).abs() - plan.half).max(Vec2::ZERO).length() < DOOR;
        if let Some(seat) = seat_at_hand(vehicle, body, mine).filter(|_| near) {
            let line = format!("F  RIDE WITH {}", name.to_uppercase());
            prompt.offer(RIDE_RANK, line.clone());
            if pressed.takes(Action::EnterCar, &prompt, &line) {
                told.get_in.write(GetIn { who: me, car: w.car, seat, force: false });
            }
        }
    }

    // ---- where to
    let map: &Map = &streets.map;
    let lures = order == Order::Lure;
    let rush = wanted.stars > 0 || fights || lures;
    let seen_there = |q: Vec2| seen(&town, &view, Vec3::new(q.x, my.at.y, q.y));
    let mut pace = match (rush, devil) {
        (true, true) => (w.limit * 1.9).max(27.0),
        (true, false) => (w.limit * 1.6).max(22.0),
        (false, _) => w.limit * (0.95 + better + if devil { 0.15 } else { 0.0 }),
    };
    let mut stop = true;
    // Where somebody else has the place, one stops behind them.
    w.still = if speed.abs() < 0.3 { w.still + clock.dt } else { 0.0 };
    let there = |w: &Wheel| {
        let left = w.driver.left(pose.at);
        w.driver.arrived(pose) || left < 9.0 && w.still > 0.3 || left < 28.0 && w.still > 2.5 && !w.driver.at_red()
    };
    let from = || map.nearest_lane(pose.at, Some(yaw));
    let fresh = w.driver.is_stuck() && now - w.planned > 6.0;
    let goes = if w.over || dead || enters {
        false
    } else if aboard {
        (w.fetch, w.came, w.lost) = (false, false, 0.0);
        // The mark goes out just before they are there.
        let kept = if let Goal::Mark(m) = w.goal { Some(m).filter(|m| m.distance(pose.at) < 90.0) } else { None };
        let mark = marker.0.or(kept).filter(|m| w.been != Some(*m));
        let goal = match mark {
            _ if w.stands => Goal::Kerb,
            Some(m) => Goal::Mark(m),
            None => Goal::Around,
        };
        let short = goal == Goal::Around && w.driver.left(pose.at) < 70.0;
        if (goal != w.goal || short || fresh)
            && let Some(a) = from()
        {
            w.limit = map.lanes[a.lane].limit;
            let line = match goal {
                Goal::Mark(m) => way(map, pose.at, yaw, m, None).map(|(mut line, _, b)| {
                    ends(&mut line, w.car, b, &cars);
                    line
                }),
                Goal::Kerb => {
                    // As soon as they can stop.
                    let at = a.at + a.way * (14.0 + speed.max(0.0) * speed.max(0.0) / 6.0);
                    let b = map.nearest_lane(at, Some(yaw)).unwrap_or(a);
                    let mut line = vec![pose.at, b.at];
                    if !map.in_junction(b.at) {
                        ends(&mut line, w.car, b, &cars);
                    }
                    Some(line)
                }
                _ => None,
            };
            let mut line = line.unwrap_or_else(|| map.onward(a, AROUND));
            if line.is_empty() {
                line.push(pose.at + forward(yaw) * 20.0);
            }
            w.takes(goal, line, pose.at, now);
        }
        stop = goal != Goal::Around;
        if let Goal::Mark(m) = w.goal
            && there(w)
        {
            (w.stands, w.been, w.goal) = (true, Some(m), Goal::Kerb);
            say(&mut told.say, who, "Here we are.");
        }
        !(w.stands && there(w))
    } else if lures {
        // Anywhere, as long as it is away and heard.
        if (w.goal != Goal::Around || w.driver.left(pose.at) < 70.0 || fresh)
            && let Some(a) = from()
        {
            w.limit = map.lanes[a.lane].limit;
            w.takes(Goal::Around, map.onward(a, AROUND), pose.at, now);
        }
        if now > w.honks + 1.6 {
            w.honks = now + 0.7;
        }
        stop = false;
        w.goal == Goal::Around
    } else if my_seat.is_none() && (w.fetch || w.own && order == Order::Follow && far > 25.0) {
        // To the kerb nearest to the player.
        let moved = !matches!(w.goal, Goal::Fetch(to) if to.distance(mine) < 25.0);
        if (moved && now - w.planned > 2.0 || fresh)
            && let Some((mut line, a, b)) = way(map, pose.at, yaw, mine, None)
        {
            w.limit = map.lanes[a.lane].limit;
            ends(&mut line, w.car, b, &cars);
            w.takes(Goal::Fetch(mine), line, pose.at, now);
        }
        if there(w) && matches!(w.goal, Goal::Fetch(_)) && !moved {
            if std::mem::take(&mut w.fetch) {
                (w.honks, w.came) = (now + 0.5, true);
                say(&mut told.say, who, "Get in!");
            }
            false
        } else {
            matches!(w.goal, Goal::Fetch(_))
        }
    } else if my_seat.is_some() && order == Order::Follow {
        // After the player's car, whatever the lights say: they would lose it.
        let new = w.goal != Goal::After || now - w.planned > 2.0 || fresh;
        if new {
            let line = way(map, pose.at, yaw, mine, Some(my.yaw)).map_or_else(|| vec![pose.at, mine], |w| w.0);
            w.takes(Goal::After, line, pose.at, now);
        }
        stop = false;
        pace = after(my.velocity.with_y(0.0).length(), w.driver.left(pose.at).max(far));
        w.goal == Goal::After && pace > 0.3
    } else {
        w.goal = Goal::None;
        false
    };

    // ---- they lost each other: round a corner again when nobody looks
    let comes = !aboard && (w.fetch || order == Order::Follow) && far > FAR;
    w.lost = if comes { w.lost + clock.dt } else { 0.0 };
    if w.lost > 3.0 && !dead {
        w.lost = 1.5;
        let taken = |q: Vec2| cars.iter().any(|c| flat(c.1.at).distance(q) < 9.0);
        if !seen(&town, &view, body.at)
            && let Some(s) = map.comes_from(mine, 45.0, 100.0, 75.0, |q| seen_there(q) || taken(q))
        {
            let at = Vec3::new(s.at.x, town.solids.ground(s.at, my.at.y + 1.0, my.at.y), s.at.y);
            told.teleport.write(Teleport { who: w.car, at, yaw: heading(s.way) });
            (w.goal, w.planned, w.lost) = (Goal::None, 0.0, 0.0);
            return;
        }
    }

    // ---- the feet
    let feet = if goes {
        let (mut free, block) = gap(w.car, pose, half, &w.driver, &cars, &feet);
        if !rush
            && w.goal != Goal::After
            && let Some(red) = w.driver.lights(pose, half.z, &lines.0)
        {
            free = free.min(red);
        }
        // Whoever is in a hurry does not wait behind somebody who might drive on.
        let hurry = rush || w.goal == Goal::After;
        let block = block.map(|b| Block { manned: b.manned && !hurry, ..b });
        // With the nose against a row of cars the way out is back.
        if w.still > 2.5 && free < 3.5 && !w.driver.at_red() && !block.is_some_and(|b| b.manned) {
            w.back = 1.8;
        }
        if w.still > 3.0 && w.still % 3.0 < clock.dt {
            info!(
                "{:.1} {name} stands at {:.0}, {:.0} for {:.0} s: {free:.1} m free, {:?}, {:?}, stuck {}, red {}, back {:.1}, {:.0} m left",
                now,
                pose.at.x,
                pose.at.y,
                w.still,
                block.map(|b| b.at),
                w.goal,
                w.driver.is_stuck(),
                w.driver.at_red(),
                w.back,
                w.driver.left(pose.at)
            );
        }
        if w.back > 0.0 {
            w.back -= clock.dt;
            let off = w.driver.beside(pose.at).map_or(0.0, |(_, way)| oc_missions::map::turn(yaw, heading(way)));
            if w.back <= 0.0 {
                (w.goal, w.planned) = (Goal::None, 0.0);
            }
            Feet { drive: -0.7, steer: if off > 0.0 { -1.0 } else { 1.0 }, handbrake: false }
        } else {
            let round = w.driver.round(pose, half.x, free, block, clock.dt);
            round.unwrap_or_else(|| w.driver.step(pose, pace, free, stop, clock.dt))
        }
    } else {
        Feet { drive: if speed > 0.5 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: true }
    };
    let honks = now < w.honks;
    if let Ok((_, _, mut v, mut pedals, _)) = cars.get_mut(w.car) {
        *pedals = Pedals { drive: feet.drive, steer: feet.steer, handbrake: feet.handbrake };
        if v.horn != honks {
            v.horn = honks;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_brakes_for_a_car_from_the_side_and_not_for_one_that_is_through_before() {
        let (me, half) = (Pose { at: Vec2::ZERO, yaw: 0.0, speed: 15.0 }, Vec3::new(0.9, 0.7, 2.1));
        let to = forward(0.0);
        let side = |off: f32| to * 25.0 + left(to) * off;
        let free = crossing(me, half, side(17.0), left(to) * -10.0, 0.9).expect("they meet");
        assert!((15.0..24.0).contains(&free), "{free}");
        assert_eq!(crossing(me, half, side(2.0), left(to) * -10.0, 0.9), None, "gone by then");
        assert_eq!(crossing(me, half, side(17.0), Vec2::ZERO, 0.9), None);
        assert_eq!(crossing(me, half, to * 20.0, to * 5.0, 0.9), None, "one ahead is no crossing");
    }

    #[test]
    fn whoever_comes_after_keeps_their_distance() {
        assert!(after(15.0, 60.0) > 25.0);
        assert!((after(15.0, 16.0) - 15.0).abs() < 0.01);
        assert_eq!(after(0.0, 10.0), 0.0);
    }

    #[test]
    fn one_gets_in_where_one_stands_and_never_on_the_drivers_lap() {
        let car = Body { half: Vec3::new(1.0, 0.7, 2.0), ..default() };
        let mut v = Vehicle { model: "mote_hatch".into(), shape: 1.0, ..default() };
        v.seats[0] = Some(Entity::PLACEHOLDER);
        let (l, r) = (left(forward(0.0)) * 1.5, left(forward(0.0)) * -1.5);
        assert_eq!((seat_at_hand(&v, &car, r), seat_at_hand(&v, &car, l)), (Some(1), Some(2)));
        v.seats[1] = Some(Entity::PLACEHOLDER);
        assert_eq!(seat_at_hand(&v, &car, r), Some(2));
    }
}
