//! The front doors of the shops, the flats and the towers, see [`oc_interiors::doors`]: they open for the player, for passers-by and
//! for the police, and are solid while they are shut. A shop's is locked outside its hours, see `closed`; from inside it opens all the same.
//!
//! Cost: only the doors near the player move, some ten at a time; the others hang there shut and are drawn like the street's things.

use super::{
    closed::{Closed, Goals},
    lifts::Lifts,
    rooms::Rooms,
    shapes::dress,
    solids::{edit, key},
};
use crate::{
    collide::World,
    core::Between,
    game::Game,
    lives::Shared,
    look::*,
    stage::{Drawn, Patch, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_contract::{
    Action, Body, Clock, Dead, Focus, Menu, Person, Phase, PlaySound, Player, Pressed, Prompt, Role, Say, Seated, Spoken, Town, View,
    Wanted,
};
use oc_economy::{house, plugin::Holdings};
use oc_interiors::{
    Kind,
    doors::{self, Door, Leaf, Style, Walker},
};
use std::collections::HashMap;

/// Doors farther from the player than this stay shut, and nothing stops at them.
const NEAR: f32 = 45.0;

pub struct DoorsJoin;
impl Plugin for DoorsJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Doors>()
            .add_systems(Update, swing.in_set(Between::Answer).after(super::rooms::solids).run_if(resource_exists::<Town>))
            // The street doors join the doors once the residents are in: after the lives' attach and watch (both before Think, which asks
            // the same residents), and before Think, so that `swing` (Answer) and `knock` (Think) see them.
            .add_systems(Update, street.after(crate::lives::watch).before(Phase::Think).run_if(crate::lives::is_loaded))
            .add_systems(Update, knock.in_set(Phase::Think).run_if(crate::lives::is_loaded));
    }
}
/// Hangs them in the picture.
pub struct DoorsPlugin;
impl Plugin for DoorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (hang, turn, panes).chain().in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

struct Hung {
    door: Door,
    leaf: Leaf,
    /// It stands in the way right now.
    solid: bool,
}
#[derive(Resource)]
pub struct Doors(Vec<Hung>);
impl FromWorld for Doors {
    fn from_world(world: &mut bevy::prelude::World) -> Doors {
        let rooms = world.get_resource_or_init::<Rooms>();
        Doors(doors::doors(&rooms.0).into_iter().map(|door| Hung { door, leaf: Leaf::default(), solid: false }).collect())
    }
}
impl Doors {
    pub fn all(&self) -> impl Iterator<Item = &Door> {
        self.0.iter().map(|h| &h.door)
    }
    /// How far the door nearest to a place is open.
    pub fn open_at(&self, at: Vec3) -> Option<f32> {
        let far = |h: &Hung| Vec3::new(h.door.middle.x, h.door.low, h.door.middle.y).distance(at);
        let near = self.0.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
        (far(near) < 6.0).then_some(near.leaf.open)
    }
    /// Whether the door of the lift in this room is quite shut.
    pub fn shut(&self, room: usize) -> bool {
        self.0.iter().all(|h| h.door.room != room || h.door.style != Style::Lift || h.leaf.open == 0.0)
    }
}

type Folk<'w, 's> =
    Query<'w, 's, (&'static Body, Option<&'static Person>), (Or<(With<Person>, With<oc_police::wants::Dog>)>, Without<Seated>)>;

pub fn swing(
    mut town: ResMut<Town>,
    game: Option<ResMut<Game>>,
    (clock, view, wanted): (Res<Clock>, Option<Res<View>>, Res<Wanted>),
    (closed, rooms, goals, stranger): (Res<Closed>, Res<Rooms>, Goals, Res<super::burgle::Stranger>),
    (lifts, holdings): (Res<Lifts>, Option<Res<Holdings>>),
    mut doors: ResMut<Doors>,
    folk: Folk,
    hero: Query<&Body, With<Player>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let (Some(mut game), Ok(me)) = (game, hero.single()) else { return };
    let here = Vec2::new(me.at.x, me.at.z);
    if town.is_changed() {
        // A new city: nothing hangs in it yet.
        doors.bypass_change_detection().0.iter_mut().for_each(|d| d.solid = false);
    }
    let near = |d: &Hung| d.door.middle.distance_squared(here) < NEAR * NEAR;
    if !doors.0.iter().any(|d| near(d) || d.solid || d.leaf.open > 0.0) {
        return;
    }
    let goals = goals.all();
    // The staff have a key, and the police get in after somebody.
    let has_key = |p: Option<&Person>| match p.map(|p| p.role) {
        Some(Role::Shopkeeper) => true,
        Some(Role::Officer) | None => wanted.stars > 0,
        _ => false,
    };
    let who: Vec<(Walker, bool)> = (folk.iter())
        .filter(|(b, _)| b.at.distance_squared(me.at) < (NEAR + 6.0) * (NEAR + 6.0))
        .map(|(b, p)| (Walker { at: b.at, velocity: Vec2::new(b.velocity.x, b.velocity.z) }, b.at != me.at && has_key(p)))
        .collect();
    let mut changes: Vec<(usize, bool)> = Vec::new();
    for (i, d) in doors.bypass_change_detection().0.iter_mut().enumerate() {
        if !near(d) {
            d.leaf = Leaf::default();
            if std::mem::take(&mut d.solid) {
                changes.push((i, false));
            }
            continue;
        }
        // The flat on the top storey is for its owner.
        let mine = |id: &str| match id {
            id if house::for_sale(id) => holdings.as_ref().is_some_and(|h| h.0.homes.contains(id)),
            _ => stranger.opens(id),
        };
        // A home's street door belongs to no room: nothing locks it but its shut leaf, and the walkers who are let through it.
        let locked = !d.door.is_street() && {
            let room = &rooms.0[d.door.room];
            closed.locked(d.door.room, room, clock.hour, &goals) || room.kind == Kind::Apartment && !mine(room.name)
        };
        let beside = || who.iter().filter(|(w, _)| Vec2::new(w.at.x, w.at.z).distance_squared(d.door.middle) < 36.0);
        let from = if d.door.style == Style::Lift {
            lifts.opens(d.door.room).then_some(1.0)
        } else {
            beside().find_map(|(w, key)| d.door.wants(w).filter(|from| *from < 0.0 || *key || !locked))
        };
        // Nor does it shut in the picture's face, while one still looks in from the street.
        let looks = |v: &View| d.door.between(v.eye, me.at + Vec3::Y * 1.4);
        let blocked = beside().any(|(w, _)| d.door.blocks(&d.leaf, w.at)) || view.as_deref().is_some_and(looks);
        let was = d.leaf.open;
        if d.leaf.tick(from, blocked, clock.dt) && (was == 0.0 || d.leaf.open == 0.0) {
            let (name, volume) = if d.door.style == Style::Slides {
                ("tram_door", 0.5)
            } else if d.door.style == Style::Lift {
                ("bus_door", 0.35)
            } else {
                ("door", 0.8)
            };
            let at = Vec3::new(d.door.middle.x, d.door.low + 1.0, d.door.middle.y);
            sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch: 1.0 });
        }
        if d.solid != d.leaf.shut() {
            d.solid = d.leaf.shut();
            changes.push((i, d.solid));
        }
    }
    if changes.is_empty() {
        return;
    }
    edit(&mut town, &mut game, |world: &mut World| {
        for (i, solid) in changes {
            match solid {
                true => world.put(key("door", i), doors.0[i].door.solid()),
                false => world.remove(key("door", i)),
            }
        }
    });
}

#[derive(Component)]
struct Hangs {
    door: usize,
    leaf: usize,
}

fn mesh(door: &Door, broken: bool) -> Builder {
    let mut out = Builder::default();
    for (centre, size, colour, glass) in door.boxes().into_iter().filter(|b| !(broken && b.3)) {
        let layer = if door.style == Style::Wood { Layer::Boards } else { Layer::Plain };
        let paint = if glass { Paint::new(colour, Layer::Glass).code(PANE) } else { Paint::new(colour, layer) };
        // Of a pane only the two broad sides.
        out.cuboid(centre, size / 2.0, Mat3::IDENTITY, if glass { 0b11_0000 } else { 0x3f }, paint, paint);
    }
    out
}

fn place((at, yaw): (Vec3, f32)) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw))
}

/// Once the residents are in the game: the street doors of the homes join the doors, which then hang and open like the others.
fn street(mut doors: ResMut<Doors>, shared: Res<Shared>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) || !street_doors_on() {
        return;
    }
    let slot = shared.lock();
    let Some(residents) = slot.as_ref() else { return };
    doors.0.extend(residents.lives.doors.iter().map(|e| Hung {
        door: doors::street(e.at, e.out, e.ground, e.style, e.colour),
        leaf: Leaf::default(),
        solid: false,
    }));
}

/// The street doors are on unless `OPENCITY_NO_STREET_DOORS` is set: the switch for measuring what they cost (no door is hung, no knock).
fn street_doors_on() -> bool {
    std::env::var_os("OPENCITY_NO_STREET_DOORS").is_none()
}

/// Each door that has no entities yet gets one for each leaf (doors of one size share their mesh). Doors added later are hung then.
fn hang(mut commands: Commands, stage: Res<Stage>, doors: Res<Doors>, mut meshes: ResMut<Assets<Mesh>>, mut hung: Local<usize>) {
    if *hung >= doors.0.len() {
        return;
    }
    let from = std::mem::replace(&mut *hung, doors.0.len());
    let mut known: HashMap<(Style, IVec2), (Drawn, Handle<Mesh>)> = HashMap::new();
    for (door, d) in doors.0.iter().enumerate().skip(from) {
        let size = (d.door.size() * 1000.0).round().as_ivec2();
        let (drawn, broken) = known.entry((d.door.style, size)).or_insert_with(|| {
            let whole = dress(&stage, &mut meshes, mesh(&d.door, false).finish());
            (whole, meshes.add(mesh(&d.door, true).finish().0))
        });
        let panes = Panes { whole: drawn.0.0.clone(), broken: broken.clone() };
        for (leaf, at) in d.door.leaves(&d.leaf).into_iter().enumerate() {
            let patch = Patch { centre: d.door.middle, detail: true, gone: false };
            commands.spawn((
                drawn.clone(),
                place(at),
                MeshTag::new(TAG_DETAIL),
                patch,
                Hangs { door, leaf },
                panes.clone(),
                Visibility::Hidden,
            ));
        }
    }
}

/// What is left of a door when its glass is on the floor.
#[derive(Component, Clone)]
struct Panes {
    whole: Handle<Mesh>,
    broken: Handle<Mesh>,
}
fn panes(closed: Res<Closed>, doors: Res<Doors>, mut leaves: Query<(&Hangs, &Panes, &mut Mesh3d)>, mut was: Local<bool>) {
    let any = doors.0.iter().any(|d| closed.smashed(d.door.room));
    if !any && !std::mem::replace(&mut *was, any) {
        return;
    }
    *was = any;
    for (h, panes, mut mesh) in &mut leaves {
        let wants = if closed.smashed(doors.0[h.door].door.room) { &panes.broken } else { &panes.whole };
        if mesh.0 != *wants {
            mesh.0 = wants.clone();
        }
    }
}

fn turn(doors: Res<Doors>, mut leaves: Query<(&Hangs, &mut Transform)>, mut moved: Local<Vec<Leaf>>) {
    moved.resize(doors.0.len(), Leaf::default());
    if doors.0.iter().zip(&*moved).all(|(d, was)| d.leaf.open == was.open) {
        return;
    }
    for (h, mut at) in &mut leaves {
        let d = &doors.0[h.door];
        if d.leaf.open != moved[h.door].open {
            at.set_if_neq(place(d.door.leaves(&d.leaf)[h.leaf]));
        }
    }
    moved.iter_mut().zip(&doors.0).for_each(|(was, d)| *was = d.leaf);
}

/// Where the player stands before a home's street door: outside it, at the height of the leaf and within reach.
const KNOCK_REACH: f32 = 1.3;
/// Seconds until the same door is knocked on again.
const KNOCK_AGAIN: f64 = 6.0;
const KNOCK_DAY: [&str; 4] = ["Who is it?", "We're not buying anything.", "Hang on, I'm coming.", "Oh, it's you. Not now."];
const KNOCK_NIGHT: [&str; 2] = ["It's gone midnight. Go away.", "Nobody's answering. Try the morning."];

/// At a home's street door, from outside: the player knocks. Somebody answers now and then, dry; the door stays shut to the player,
/// who walks round, and only the residents go through it (see [`swing`]).
fn knock(
    doors: Res<Doors>,
    shared: Option<Res<Shared>>,
    clock: Res<Clock>,
    (menu, mut pressed, mut prompt): (Res<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    player: Query<&Body, (With<Player>, Without<Seated>, Without<Dead>)>,
    (mut sound, mut say): (MessageWriter<PlaySound>, MessageWriter<Say>),
    mut last: Local<f64>,
    mut answer: Local<Option<(f64, &'static str)>>,
) {
    if let Some((at, text)) = *answer
        && clock.seconds > at
    {
        *answer = None;
        say.write(Say { who: "Behind the door".into(), text: text.into(), seconds: 2.8, kind: Spoken::Street });
    }
    let Ok(me) = player.single() else { return };
    if !street_doors_on() || !menu.owner.is_empty() || pressed.focus != Focus::Game {
        return;
    }
    let my = Vec2::new(me.at.x, me.at.z);
    // A hung street door, or else a known wood door of a house (never glass): its middle, to tell the day by.
    let street = doors.all().find(|d| {
        let p = d.from(my);
        d.is_street() && (me.at.y - d.low).abs() < 1.2 && p.x.abs() < d.half + 0.3 && (0.0..KNOCK_REACH).contains(&p.y)
    });
    let at = match street {
        Some(d) => d.middle,
        None => {
            let Some(found) = shared.as_ref().and_then(|s| {
                let slot = s.lock();
                let r = slot.as_ref()?;
                r.lives.knockable.iter().find_map(|&(outside, inside)| {
                    let out = (outside - inside).normalize_or_zero();
                    let p = my - outside;
                    let (along, across) = (p.dot(out), p.dot(Vec2::new(-out.y, out.x)));
                    ((0.0..KNOCK_REACH).contains(&along) && across.abs() < 1.2).then_some(outside)
                })
            }) else {
                return;
            };
            found
        }
    };
    if clock.seconds - *last < KNOCK_AGAIN {
        return;
    }
    let line = "E  KNOCK";
    prompt.offer(19, line);
    if pressed.takes(Action::Interact, &prompt, line) {
        *last = clock.seconds;
        sound.write(PlaySound { name: "knock".into(), at: Some(me.at + Vec3::Y * 1.4), volume: 0.9, pitch: 1.0 });
        // The same people live there every day, and are not always in: one door in four stays quiet.
        let seed = (at.x * 7.0 + at.y * 3.0).abs() as usize;
        let now = clock.day as usize * 3 + (clock.hour / 4.0) as usize;
        let night = !(8.0..22.0).contains(&clock.hour);
        *answer = match (seed + now) % 4 {
            0 => None,
            _ if night => Some((clock.seconds + 1.6, KNOCK_NIGHT[(seed + now) % KNOCK_NIGHT.len()])),
            _ => Some((clock.seconds + 1.6, KNOCK_DAY[(seed + now / 2) % KNOCK_DAY.len()])),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody sees or shoots through a shut door, but whoever looks for a way knows that it opens.
    #[test]
    fn a_way_leads_through_a_shut_door() {
        let all = doors::doors(&Rooms::default().0);
        let d = &all[0];
        let mut world = World::from_boxes(vec![d.solid()]);
        let (from, to) = (d.middle + Vec2::Y * d.out * 2.0, d.middle - Vec2::Y * d.out * 2.0);
        let (eye, way) = (Vec3::new(from.x, d.low + 1.4, from.y), Vec3::NEG_Z * d.out);
        let feet = Vec3::new(from.x, d.low, from.y);
        assert!(world.sweep(eye, way, 4.0, 0.05) < 2.1);
        assert!(oc_police::nav::clear(&world, feet, to, &[]));
        // A wall in the same place is another matter.
        let mut wall = d.solid();
        wall.gives = false;
        world.put(1, wall);
        assert!(!oc_police::nav::clear(&world, feet, to, &[]));
    }

    /// What is drawn is no larger than what stands in the way, and cheap.
    #[test]
    fn doors_are_as_large_as_their_solids_and_cheap() {
        for d in doors::doors(&Rooms::default().0) {
            let size = d.size();
            let least = if d.style == Style::Lift { 0.5 } else { 0.8 };
            assert!(size.x > least && size.x < 1.3 && size.y > 2.0 && size.y < 2.9, "{size}");
            assert!(mesh(&d, false).triangles() < 90);
            let solid = d.solid();
            assert!(solid.top() > d.low + size.y && solid.bottom() < d.low + 0.01);
        }
    }
}
