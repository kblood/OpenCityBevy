//! The player sits down where anybody could: on the benches of the streets, the boardwalk and the zoo, on the chairs, stools, booths
//! and sofas in the rooms. They walk to the seat, sit down and get up again; nobody jumps.
//!
//! Cost: one look through the list of seats in a frame, and only while the player stands or walks.

use super::{partner::Partner, rooms::Rooms, solids::Hidden};
use crate::collide::World;
use bevy::prelude::*;
use oc_contract::*;
use oc_figures::{figure::Perch as Hips, wants::Posed};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Behind everything else that E does there.
const RANK: u8 = 0;
/// Right before a stool one sits down on it. From between the stools one orders, as from the rest of the counter.
const STOOL: (f32, f32, u8) = (0.6, 0.75, 6);
const LINE: &str = "E  SIT DOWN";
const UP: &str = "E  GET UP";
/// How near one must be to a seat, or to the place before it.
const REACH: f32 = 1.3;
const TALL: f32 = 1.7;
const RADIUS: f32 = 0.3;
/// Seconds for sitting down and for getting up.
const TAKES: f32 = 0.55;
const GIVES_UP: f32 = 3.0;
/// The line for getting up goes away after this.
const TELLS: f32 = 5.0;

pub struct SittingJoin;
impl Plugin for SittingJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sitting>().add_systems(
            Update,
            (
                places.in_set(Phase::Think),
                (offers, joins).chain().in_set(Phase::Think).after(places),
                (sits, friend_sits).chain().after(Phase::Think).before(Phase::Move),
            )
                .run_if(resource_exists::<Town>),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    /// On the ground under the hips. A bench finds its ground when somebody comes.
    at: Vec3,
    /// The top of the seat over that.
    up: f32,
    yaw: f32,
    from: Option<Vec2>,
    /// The street's bench it belongs to: that may lie broken, or not be there today.
    bench: Option<Vec2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// To the place before the seat.
    Goes,
    Lowers,
    Sits,
    Rises,
}
#[derive(Clone, Copy, Debug)]
struct Now {
    place: Place,
    /// Where they stand before and after.
    stand: Vec3,
    step: Step,
    /// Seconds in this step.
    time: f32,
    /// They have let go of the keys they came with.
    still: bool,
}
#[derive(Resource, Default)]
pub struct Sitting {
    all: Vec<Place>,
    now: Option<Now>,
    /// The friend who comes along, beside the player.
    friend: Option<(Entity, Now)>,
    /// No seat for them was found before that.
    looked: f64,
}
impl Sitting {
    /// Whether this friend is on the way to a seat, on it, or getting up from it.
    pub fn has(&self, friend: Entity) -> bool {
        self.friend.is_some_and(|f| f.0 == friend)
    }
    /// Both of them sit.
    pub fn together(&self) -> bool {
        self.sits() && self.friend.is_some_and(|f| f.1.step == Step::Sits)
    }
    pub fn sits(&self) -> bool {
        self.now.is_some_and(|n| n.step == Step::Sits)
    }
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

/// Two on each bench, where the people of the streets sit too.
fn on_bench(middle: Vec2, y: f32, yaw: f32, up: f32) -> [Place; 2] {
    [0.45, -0.45].map(|along| {
        let at = middle + ahead(yaw) * 0.08 + ahead(yaw + FRAC_PI_2) * along;
        Place { at: Vec3::new(at.x, y, at.y), up, yaw, from: None, bench: Some(middle) }
    })
}

fn places(town: Res<Town>, rooms: Res<Rooms>, mut sitting: ResMut<Sitting>) {
    if !town.is_changed() && !sitting.all.is_empty() {
        return;
    }
    let mut all: Vec<Place> =
        (oc_interiors::seats(&rooms.0).into_iter()).map(|s| Place { at: s.at, up: s.up, yaw: s.yaw, from: s.from, bench: None }).collect();
    for p in town.city.tiles.iter().flat_map(|t| &t.props).filter(|p| p.kind == "bench") {
        all.extend(on_bench(Vec2::new(p.x, p.z), p.y, p.yaw, 0.48));
    }
    for (at, yaw) in oc_citylife::places::BENCHES.into_iter().chain(oc_zoo::layout::BENCHES.iter().copied()) {
        let before = at + ahead(yaw) * 0.8;
        all.extend(on_bench(at, town.solids.ground(before, 1.0, 0.0), yaw, 0.45));
    }
    sitting.all = all;
}

/// Where somebody can stand who wants to sit there, the nearest to where they are.
fn stand(place: &Place, me: Vec2, solids: &World) -> Option<Vec3> {
    let seat = flat(place.at);
    let beside =
        [0.0, FRAC_PI_2, -FRAC_PI_2, PI].map(|turn| seat + ahead(place.yaw + turn) * if place.bench.is_some() { 0.7 } else { 0.62 });
    let all: &[Vec2] = match &place.from {
        Some(from) => std::slice::from_ref(from),
        // Nobody climbs over the back of a bench, nor over whoever sits beside them.
        None if place.bench.is_some() => &beside[..1],
        None => &beside,
    };
    let free = |p: &Vec2| {
        let y = solids.ground(*p, place.at.y + 0.3, 0.0);
        let fits = (y - place.at.y).abs() < 0.3 && solids.slide(*p, RADIUS, y + 0.35, y + TALL).1.is_none();
        fits.then_some(Vec3::new(p.x, y, p.y))
    };
    all.iter().filter_map(free).min_by(|a, b| flat(*a).distance_squared(me).total_cmp(&flat(*b).distance_squared(me)))
}

/// Somebody is where one would sit.
fn on(b: &Body, seat: Vec3) -> bool {
    flat(b.at).distance_squared(flat(seat)) < 0.25 && (b.at.y - seat.y).abs() < 1.0
}
/// Where one stands before this seat, if it is there and nobody has it.
fn free(p: &Place, me: Vec2, town: &Town, hidden: &Hidden, taken: &dyn Fn(Vec3) -> bool) -> Option<Vec3> {
    let there = p.bench.is_none_or(|b| !hidden.has(Hidden::key(b)) && town.solids.ground(flat(p.at), p.at.y + 1.2, 0.0) > p.at.y + 0.3);
    stand(p, me, &town.solids).filter(|_| there && !taken(p.at))
}

type Hero = (&'static Body, &'static Act, Has<Seated>, Has<Dead>);

fn offers(
    (town, hidden, held, menu): (Res<Town>, Res<Hidden>, Res<Held>, Res<Menu>),
    mut sitting: ResMut<Sitting>,
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    hero: Query<Hero, With<Player>>,
    folk: Query<&Body, (With<Person>, Without<Player>, Without<Seated>)>,
    living: Option<Res<oc_economy::plugin::Living>>,
) {
    let Ok((body, act, seated, dead)) = hero.single() else { return };
    if let Some(now) = &mut sitting.now {
        if now.step == Step::Sits && now.time < TELLS {
            prompt.offer(RANK, UP);
            if pressed.takes(Action::Interact, &prompt, UP) {
                (now.step, now.time) = (Step::Rises, 0.0);
            }
        }
        return;
    }
    let walks = Vec2::new(body.velocity.x, body.velocity.z).length() < 2.6 && body.velocity.y.abs() < 1.0;
    let busy = living.is_some_and(|l| l.busy()) || !menu.owner.is_empty();
    if seated || dead || busy || held.aiming || !walks || *act != Act::Move || pressed.focus != Focus::Game {
        return;
    }
    let me = flat(body.at);
    let far = |p: &Place| {
        let far = flat(p.at).distance(me);
        p.from.map_or(far, |f| far.min(f.distance(me)))
    };
    let mut near: Vec<&Place> = sitting.all.iter().filter(|p| (p.at.y - body.at.y).abs() < 0.6 && far(p) < REACH).collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let taken = |seat: Vec3| folk.iter().any(|b| on(b, seat));
    let found = near.into_iter().find_map(|p| Some((*p, free(p, me, &town, &hidden, &taken)?)));
    let Some((place, stand)) = found else { return };
    let stool = place.up > STOOL.0 && flat(place.at).distance(me) < STOOL.1;
    prompt.offer(if stool { STOOL.2 } else { RANK }, LINE);
    if pressed.takes(Action::Interact, &prompt, LINE) {
        sitting.now = Some(Now { place, stand, step: Step::Goes, time: 0.0, still: false });
    }
}

/// The hips are on the seat and the feet on the floor, or on the ring of a stool.
fn pose(up: f32) -> Posed {
    let foot = (up - 0.5).max(0.0);
    let feet = [0.12, -0.12].map(|x| Vec3::new(x, foot * 0.8, 0.4 - foot * 0.3));
    Posed { perch: Hips::Sit, hips: Vec3::Y * (up + 0.02), turn: Quat::IDENTITY, hands: None, feet, lean: 0.02 }
}

fn turned(from: f32, to: f32) -> f32 {
    (to - from + TAU * 1.5).rem_euclid(TAU) - PI
}

type SitterItem<'w> = (Entity, Mut<'w, Body>, Mut<'w, Motion>, Mut<'w, Walk>, Mut<'w, Act>, bool, bool);
type Sitter = (Entity, &'static mut Body, &'static mut Motion, &'static mut Walk, &'static mut Act, Has<Seated>, Has<Dead>);

/// Brings the player there, lowers them and lets them up again. Core has already set its own wish for this frame.
fn sits(
    mut commands: Commands,
    (clock, pressed): (Res<Clock>, Res<Pressed>),
    mut sitting: ResMut<Sitting>,
    mut hero: Query<Sitter, With<Player>>,
) {
    let Some(mut now) = sitting.now else { return };
    let Ok(mut who) = hero.single_mut() else { return };
    let pushes = pressed.focus == Focus::Game && pressed.step.length() > 0.4;
    now.still |= !pushes;
    let leaves = pushes && now.still || now.step != Step::Goes && pressed.now(Action::Jump);
    sitting.now = step(&mut commands, now, clock.dt, leaves, &mut who);
}

/// A friend who comes along sits down near the player.
fn joins(
    (town, hidden, clock, partner): (Res<Town>, Res<Hidden>, Res<Clock>, Option<Res<Partner>>),
    mut sitting: ResMut<Sitting>,
    folk: Query<(Entity, &Body), (With<Person>, Without<Player>, Without<Seated>)>,
) {
    let Some(mine) = sitting.now.filter(|n| n.step == Step::Sits && sitting.friend.is_none() && clock.seconds > sitting.looked) else {
        return;
    };
    let Some((who, body)) = partner.and_then(|p| p.follows()).and_then(|f| folk.get(f).ok()) else { return };
    sitting.looked = clock.seconds + 1.0;
    let seat = mine.place;
    let far = |p: &Place| flat(p.at).distance(flat(seat.at));
    if body.at.distance(seat.at) > 5.0 || (body.at.y - mine.stand.y).abs() > 0.6 {
        return;
    }
    let mut near: Vec<&Place> =
        sitting.all.iter().filter(|p| **p != seat && (p.at.y - seat.at.y).abs() < 0.6 && (0.4..4.0).contains(&far(p))).collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let taken = |seat: Vec3| folk.iter().any(|(e, b)| e != who && on(b, seat));
    // They walk straight there, so nothing may be in the way.
    let clear = |to: Vec3| {
        let (from, way) = (body.at + Vec3::Y * 0.4, (to - body.at).with_y(0.0));
        way.length() < 0.3 || town.solids.sweep(from, way.normalize(), way.length(), 0.25) > way.length() - 0.05
    };
    let found = near.into_iter().find_map(|p| Some((*p, free(p, flat(body.at), &town, &hidden, &taken).filter(|s| clear(*s))?)));
    if let Some((place, stand)) = found {
        sitting.friend = Some((who, Now { place, stand, step: Step::Goes, time: -2.0, still: true }));
    }
}

/// They get up when the player does, and when they have something else to do.
fn friend_sits(
    mut commands: Commands,
    (clock, partner): (Res<Clock>, Option<Res<Partner>>),
    mut sitting: ResMut<Sitting>,
    mut folk: Query<Sitter, (With<Person>, Without<Player>)>,
) {
    let Some((who, now)) = sitting.friend else { return };
    let stays = sitting.sits() && partner.is_some_and(|p| p.follows() == Some(who));
    sitting.friend = folk.get_mut(who).ok().and_then(|mut f| step(&mut commands, now, clock.dt, !stays, &mut f)).map(|now| (who, now));
}

/// One frame of somebody who goes to a seat, sits or gets up. Nothing when that is over.
fn step(commands: &mut Commands, mut now: Now, dt: f32, leaves: bool, who: &mut SitterItem) -> Option<Now> {
    let (me, body, motion, walk, act, seated, dead) = who;
    let place = now.place;
    now.time += dt;
    if now.step == Step::Goes {
        let way = flat(now.stand) - flat(body.at);
        let far = way.length();
        if leaves || *seated || *dead || **act != Act::Move || now.time > GIVES_UP {
            return None;
        }
        let look = if far > 0.35 { way.x.atan2(way.y) } else { place.yaw };
        let speed = if far > 0.05 { (far * 5.0).clamp(0.3, 1.6) } else { 0.0 };
        **walk = Walk { way: way.normalize_or_zero(), speed, face: Some(look), jump: false };
        if far < 0.12 && turned(body.yaw, place.yaw).abs() < 0.4 {
            (now.step, now.time, now.stand) = (Step::Lowers, 0.0, body.at);
            **motion = Motion::Guided;
            **act = Act::Sit;
            commands.entity(*me).try_insert(pose(place.up));
        }
        return Some(now);
    }
    // Shot, run over, arrested, or taken somewhere else: that is not ours any more.
    let far = body.at.distance(now.stand).min(body.at.distance(place.at));
    if *seated || *dead || **motion != Motion::Guided || far > 1.0 {
        commands.entity(*me).try_remove::<Posed>();
        if **act == Act::Sit {
            **act = Act::Move;
        }
        motion.set_if_neq(Motion::Free);
        return None;
    }
    **walk = Walk::default();
    if now.step != Step::Rises && (leaves || **act != Act::Sit) {
        // Half down is half up.
        let done = if now.step == Step::Lowers { (now.time / TAKES).min(1.0) } else { 1.0 };
        (now.step, now.time) = (Step::Rises, (1.0 - done) * TAKES);
    }
    let t = (now.time / TAKES).clamp(0.0, 1.0);
    let down = match now.step {
        Step::Lowers => t,
        Step::Rises => 1.0 - t,
        _ => 1.0,
    };
    let s = down * down * (3.0 - 2.0 * down);
    body.at = now.stand.lerp(place.at, s);
    body.yaw += turned(body.yaw, place.yaw) * (dt * 10.0).min(1.0);
    body.velocity = Vec3::ZERO;
    match now.step {
        Step::Lowers if t >= 1.0 => (now.step, now.time) = (Step::Sits, 0.0),
        Step::Rises => {
            // The legs stretch while they come forward.
            commands.entity(*me).try_remove::<Posed>();
            if **act == Act::Sit {
                **act = Act::Move;
            }
            if t >= 1.0 {
                **motion = Motion::Free;
                return None;
            }
        }
        _ => {}
    }
    Some(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb};

    /// A bench in the open with the player before it. The city is empty but for that.
    fn park() -> (App, Entity) {
        let mut app = App::new();
        let bench = Place { bench: None, ..on_bench(Vec2::ZERO, 0.0, 0.0, 0.48)[0] };
        let solids = World::from_boxes(vec![Obb::new(Vec3::Y * 0.425, Vec3::new(1.8, 0.85, 0.6), 0.0, 0.0, Kind::Solid)]);
        app.insert_resource(Town { city: default(), solids: std::sync::Arc::new(solids), folder: default() })
            .insert_resource(Clock { dt: 1.0 / 30.0, ..default() })
            .insert_resource(Sitting { all: vec![bench], ..default() })
            .init_resource::<Hidden>()
            .init_resource::<Held>()
            .init_resource::<Menu>()
            .init_resource::<Pressed>()
            .init_resource::<Prompt>()
            .add_systems(Update, (offers, sits, walk).chain());
        let body = Body { at: Vec3::new(0.6, 0.0, 1.0), ..default() };
        let me = app.world_mut().spawn((Player, body, Motion::Free, Walk::default(), Act::Move)).id();
        (app, me)
    }
    /// What core does, without the collisions.
    fn walk(clock: Res<Clock>, mut hero: Query<(&mut Body, &Walk, &Motion)>) {
        for (mut body, walk, motion) in &mut hero {
            if *motion == Motion::Free {
                let step = walk.way * walk.speed * clock.dt;
                body.at += Vec3::new(step.x, 0.0, step.y);
                body.yaw = walk.face.unwrap_or(body.yaw);
            }
        }
    }
    fn press(app: &mut App, action: Option<Action>, step: Vec2) {
        let mut pressed = app.world_mut().resource_mut::<Pressed>();
        pressed.just = action.into_iter().collect();
        pressed.step = step;
        app.world_mut().resource_mut::<Prompt>().begin();
        app.update();
    }

    #[test]
    fn the_player_walks_to_a_bench_sits_down_and_gets_up() {
        let (mut app, me) = park();
        press(&mut app, None, Vec2::ZERO);
        press(&mut app, Some(Action::Interact), Vec2::ZERO);
        let mut last = app.world().get::<Body>(me).unwrap().at;
        let mut moves = |app: &mut App, frames: usize, step: Vec2| {
            for _ in 0..frames {
                press(app, None, step);
                let at = app.world().get::<Body>(me).unwrap().at;
                assert!(at.distance(last) < 0.12, "a hop from {last} to {at}");
                last = at;
            }
            last
        };
        let seat = moves(&mut app, 60, Vec2::ZERO);
        assert!(app.world().resource::<Sitting>().sits());
        assert_eq!(*app.world().get::<Act>(me).unwrap(), Act::Sit);
        assert!(app.world().get::<Posed>(me).is_some());
        assert!(seat.distance(Vec3::new(0.45, 0.0, 0.08)) < 0.01, "{seat}");
        let up = moves(&mut app, 30, Vec2::Y);
        assert!(app.world().resource::<Sitting>().now.is_none() && app.world().get::<Posed>(me).is_none());
        assert_eq!((*app.world().get::<Act>(me).unwrap(), *app.world().get::<Motion>(me).unwrap()), (Act::Move, Motion::Free));
        assert!(up.z > 0.6, "{up}");
    }

    #[test]
    fn nobody_sits_on_somebody_else_and_whoever_is_hit_falls() {
        let (mut app, me) = park();
        let person = Person { role: Role::Civilian, seed: 1 };
        let other = app.world_mut().spawn((person, Body { at: Vec3::new(0.45, 0.0, 0.08), ..default() })).id();
        for _ in 0..3 {
            press(&mut app, Some(Action::Interact), Vec2::ZERO);
        }
        assert!(app.world().resource::<Sitting>().now.is_none(), "the seat is taken");
        app.world_mut().despawn(other);
        for i in 0..60 {
            press(&mut app, (i == 1).then_some(Action::Interact), Vec2::ZERO);
        }
        assert!(app.world().resource::<Sitting>().sits());
        *app.world_mut().get_mut::<Motion>(me).unwrap() = Motion::Free;
        *app.world_mut().get_mut::<Act>(me).unwrap() = Act::Limp;
        press(&mut app, None, Vec2::ZERO);
        assert!(app.world().resource::<Sitting>().now.is_none() && app.world().get::<Posed>(me).is_none());
        assert_eq!(*app.world().get::<Act>(me).unwrap(), Act::Limp);
    }

    /// In every room somebody can get to most of the seats, and there are some to sit on.
    #[test]
    fn the_rooms_have_seats_within_their_walls() {
        let rooms = Rooms::default().0;
        let solids = World::from_boxes(oc_interiors::solids(&rooms));
        let (mut reached, mut all) = (0, 0);
        for s in oc_interiors::seats(&rooms) {
            let room = rooms.iter().find(|r| r.holds(flat(s.at))).expect("a seat stands in no room");
            all += 1;
            let free = |p: Vec2| room.holds(p) && solids.slide(p, RADIUS, room.floor + 0.35, room.floor + TALL).1.is_none();
            let round = [0.0, FRAC_PI_2, -FRAC_PI_2, PI].map(|turn| flat(s.at) + ahead(s.yaw + turn) * 0.62);
            let can = s.from.map_or_else(|| round.into_iter().any(free), free);
            reached += usize::from(can);
            if !can {
                println!("{}: nobody gets to the seat at {}", room.name, room.from(flat(s.at)));
            }
        }
        assert!(all > 150 && reached * 10 > all * 9, "{reached} of {all}");
    }
}
