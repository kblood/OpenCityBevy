//! Joins the rules to the game through `oc-contract`: reads bodies and acts, fills two meshes with everybody in sight.

use crate::{
    acts::Doing,
    figure::{Cabin, Figure, LOCK, Load, Now, Seat, bears},
    limp::Bumper,
    looks::{Kind, Looks, Top},
    props::{Prop, prop, unknown},
    sculpt::Batch,
    wants::{
        Afloat, Airborne, CarAim, Carries, Colours, Diver, Dragged, FieldDress, FigureMesh, Glance, Hair, Holds, Lies, Lifted, Loose,
        Muzzle, OwnEyes, Posed, Rides, Stance, Wears, Wields,
    },
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use glam::Affine3A;
use oc_contract::{
    Act, Action, Attack, Body, Cast, Clock, Filming, Fired, Held, Hurt, Pastime, Pedals, Person, Phase, Player, Pressed, Role, Seated,
    Town, View, Weather,
};
use std::collections::HashMap;

/// The far shape begins here, without anything in the hands but an umbrella; from here on a pose is also new only every third frame, and from [`DIM`] on every sixth.
const FAR: f32 = 40.0;
/// How high over the ground a thing turns that can be picked up: over somebody who lies there, who would hide it.
const HOVER: f32 = 0.42;
const DIM: f32 = 80.0;
/// From here on a pose is new only every twelfth frame.
const TINY: f32 = 130.0;
const GONE: f32 = 235.0;
/// The picture is about 90 degrees wide; whoever is nearer than this is always drawn, for their shadow.
const SIGHT: f32 = 0.52;
const BESIDE: f32 = 5.0;
const SWING_SECONDS: f64 = 0.6;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Take the baked ground shadow, and for the player: see through when the camera is close.
const TAG_TINT: u32 = 0x1000_0000;
const TAG_SEE_THROUGH: u32 = 0x0800_0000;

pub struct FiguresPlugin;

impl Plugin for FiguresPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OwnEyes>().add_systems(Startup, make_meshes);
        app.add_systems(Update, (dress, feel, show).chain().in_set(Phase::Show).run_if(resource_exists::<Town>));
    }
}

/// The figure of a [`Person`]; this crate's own.
#[derive(Component)]
pub struct Drawn {
    figure: Box<Figure>,
    /// Time not yet played, for people far away.
    owed: f32,
    /// Which frames are theirs, far away. The person's own and not the entity's number: where the limp lie is read by the game.
    seed: u32,
    /// Whom the last blow was meant for, and when.
    target: Option<(Vec3, f64)>,
    /// Came in running clothes, and keeps them on.
    runs: bool,
    /// Dressed for the cold. Nobody changes where the player sees it.
    warm: bool,
}

impl Drawn {
    pub fn looks(&self) -> &Looks {
        &self.figure.looks
    }
    /// See [`Figure::held_place`]: where a thing in hand `i` is now, as this person was last drawn.
    pub fn held_place(&self, i: usize) -> Affine3A {
        self.figure.held_place(i)
    }
    /// See [`Figure::head_over_the_seat`].
    pub fn head_over_the_seat(&self) -> Vec3 {
        self.figure.head_over_the_seat()
    }
}

fn kind(role: Role) -> Kind {
    match role {
        Role::Player => Kind::Player,
        Role::Civilian | Role::Story => Kind::Civilian,
        Role::Officer => Kind::Officer,
        Role::Criminal => Kind::Criminal,
        Role::Medic => Kind::Medic,
        Role::Firefighter => Kind::Firefighter,
        Role::Shopkeeper => Kind::Shopkeeper,
        Role::Builder => Kind::Builder,
    }
}

/// The pastime where the act has room for it, or else the act.
fn doing(act: Act, pastime: Option<Pastime>) -> Doing {
    match (act, pastime) {
        (Act::Sit, Some(Pastime::Meal { table })) => return Doing::Eat { table },
        (Act::Move, Some(Pastime::Jog)) => return Doing::Jog,
        (Act::Move, Some(Pastime::Meal { .. })) => return Doing::Snack,
        (Act::Move, Some(Pastime::Take)) => return Doing::Take,
        (Act::Move, Some(Pastime::Bandage)) => return Doing::Patch,
        (Act::Move | Act::Talk | Act::CallPhone, Some(Pastime::Film { both })) => return Doing::Film { both },
        (Act::Move | Act::Talk | Act::CallPhone, Some(Pastime::Umbrella { colour })) => return Doing::Umbrella(colour),
        (Act::Move | Act::Talk | Act::CallPhone, Some(Pastime::Guitar)) => return Doing::Guitar,
        _ => {}
    }
    match act {
        Act::Move => Doing::Move,
        Act::Aim(up) => Doing::Aim(up),
        Act::Fire(up) => Doing::Fire(up),
        Act::Reload => Doing::Reload,
        Act::Punch(k) => Doing::Punch(k),
        Act::Swing(k) => Doing::Swing(k),
        Act::Block => Doing::Block,
        Act::Flinch => Doing::Flinch,
        Act::Cower => Doing::Cower,
        Act::HandsUp => Doing::HandsUp,
        Act::Lie => Doing::Lie,
        Act::Cuffed => Doing::Cuffed,
        Act::Talk => Doing::Talk,
        Act::CallPhone => Doing::CallPhone,
        Act::Cover => Doing::Cover,
        Act::Sit => Doing::Sit,
        Act::GetIn => Doing::GetIn,
        Act::GetOut => Doing::GetOut,
        Act::Limp => Doing::Limp,
    }
}

fn make_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    for (which, tag) in [(FigureMesh::Crowd, TAG_TINT | 0xffffff), (FigureMesh::Player, TAG_TINT | TAG_SEE_THROUGH | 0xffffff)] {
        let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
        commands.spawn((which, mesh, MeshTag::new(tag), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible));
    }
}

/// A shared figure for an aircraft whose pilot exists only in the picture. The hips are at the origin.
pub fn seated_mesh(mut looks: Looks, hands: [Vec3; 2]) -> (Mesh, Vec3) {
    looks.extra = None;
    let mut figure = Figure::new(looks, 2.0);
    let solids = oc_city::collide::World::default();
    let seat = Rides {
        pose: crate::wants::Perch::Sit,
        seat: Vec3::ZERO,
        turn: Quat::IDENTITY,
        hands,
        feet: [Vec3::new(0.12, -0.3, 0.52), Vec3::new(-0.12, -0.3, 0.52)],
        torso_lean: 0.0,
    };
    figure.update(&Now {
        at: Vec3::ZERO,
        yaw: 0.0,
        velocity: Vec3::ZERO,
        doing: Doing::Sit,
        wields: "",
        crouch: false,
        lean: 0.0,
        seat: Some(seat.sat()),
        gun: None,
        water: None,
        load: None,
        pulled: None,
        target: None,
        own: None,
        dt: 1.0 / 60.0,
        solids: &solids,
        cars: &[],
    });
    let head = figure.head_over_the_seat();
    let mut batch = Batch::default();
    figure.draw(false, &mut batch);
    (mesh_of(batch), head)
}

fn mesh_of(mut b: Batch) -> Mesh {
    if b.indices.is_empty() {
        // The renderer wants something: one triangle without a size.
        b.positions = vec![[0.0, -100.0, 0.0]; 3];
        (b.normals, b.uvs, b.colours, b.indices) = (vec![[0, 127, 0, 0]; 3], vec![[0.0; 2]; 3], vec![[0; 4]; 3], vec![0, 1, 2]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
        .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(b.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uvs)
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(b.colours))
        .with_inserted_indices(Indices::U32(b.indices))
}

type Dressed = (
    Entity,
    Ref<'static, Person>,
    Option<&'static Body>,
    Option<Ref<'static, Colours>>,
    Option<Ref<'static, Hair>>,
    Option<Ref<'static, FieldDress>>,
    Option<Ref<'static, Wears>>,
    Option<&'static Pastime>,
    Option<Ref<'static, Diver>>,
    Option<&'static mut Drawn>,
);

/// Out of the picture, a little beside it included, or where a person is a few dots.
fn unseen(at: Vec3, view: &View) -> bool {
    let to = at + Vec3::Y - view.eye;
    let away = to.length();
    away > DIM || to.dot(view.forward) < 0.35 * away - 1.0
}

/// A body for everybody new, and new clothes when the seed or the colours change. Passers-by who are not dressed for the weather change as
/// soon as nobody sees them, one a frame, for each is a body sewn anew.
fn dress(mut commands: Commands, mut people: Query<Dressed>, weather: Option<Res<Weather>>, view: Res<View>) {
    let cold = weather.is_some_and(|w| w.cold > 0.5);
    let mut waits = true;
    for (entity, person, body, colours, hair, field, wears, pastime, diver, drawn) in &mut people {
        let other = colours.as_ref().is_some_and(|c| c.is_changed())
            || hair.as_ref().is_some_and(|h| h.is_changed())
            || field.as_ref().is_some_and(|f| f.is_changed())
            || wears.as_ref().is_some_and(|w| w.is_changed())
            || diver.as_ref().is_some_and(|d| d.is_changed());
        let changes = waits
            && person.role == Role::Civilian
            && drawn.as_ref().is_some_and(|d| d.warm != cold)
            && body.is_some_and(|b| unseen(b.at, &view));
        waits &= !changes;
        if !person.is_changed() && !other && !changes && drawn.is_some() {
            continue;
        }
        let runs = drawn.as_ref().map_or(pastime == Some(&Pastime::Jog), |d| d.runs);
        let warm = drawn.as_ref().filter(|_| !changes).map_or(cold && person.role == Role::Civilian, |d| d.warm);
        let looks = Looks::new(kind(person.role), person.seed);
        let looks = match (field, colours) {
            _ if let Some(w) = &wears => w.0,
            (Some(f), _) => looks.in_field_dress(&f),
            (_, Some(c)) => looks.in_colours(c.top, c.legs, c.hat),
            _ if runs && warm => Looks { top: Top::Hoodie, ..looks.in_running_clothes().in_winter_clothes() },
            _ if runs => looks.in_running_clothes(),
            _ if warm => looks.in_winter_clothes(),
            _ => looks,
        };
        let looks = match hair {
            Some(h) => Looks { hair: h.0, ..looks },
            None => looks,
        };
        let looks = if diver.is_some_and(|d| d.suit) { looks.in_diving_suit() } else { looks };
        match drawn {
            Some(mut drawn) => {
                if changes {
                    drawn.warm = warm;
                }
                if drawn.figure.looks != looks {
                    drawn.figure.dress(looks);
                }
            }
            None => {
                let figure = Box::new(Figure::new(looks, (person.seed % 1000) as f32 * 0.31));
                commands.entity(entity).try_insert(Drawn { figure, owed: 0.0, seed: person.seed, target: None, runs, warm });
            }
        }
    }
}

/// Hits, shots and blows.
fn feel(
    clock: Res<Clock>,
    mut hurts: MessageReader<Hurt>,
    mut shots: MessageReader<Fired>,
    mut attacks: MessageReader<Attack>,
    mut people: Query<&mut Drawn>,
) {
    for h in hurts.read() {
        if let Ok(mut drawn) = people.get_mut(h.who) {
            drawn.figure.hit(h.push, h.at);
        }
    }
    for shot in shots.read() {
        if let Ok(mut drawn) = people.get_mut(shot.by) {
            drawn.figure.fired();
        }
    }
    for a in attacks.read() {
        if let Ok(mut drawn) = people.get_mut(a.who) {
            drawn.target = Some((a.target, clock.seconds));
        }
    }
}

type PersonRow = (
    Entity,
    &'static Body,
    &'static Act,
    &'static mut Drawn,
    Option<&'static Seated>,
    (Option<&'static Rides>, Option<&'static CarAim>, Option<&'static Afloat>, Option<&'static Posed>),
    Option<&'static Wields>,
    Option<&'static Stance>,
    Option<&'static mut Lies>,
    Option<&'static mut Muzzle>,
    Has<Player>,
    Option<&'static Transform>,
    (Option<&'static Pastime>, Has<Cast>, Option<&'static Cabin>),
);

#[derive(SystemParam)]
struct Scene<'w, 's> {
    town: Res<'w, Town>,
    clock: Res<'w, Clock>,
    view: Res<'w, View>,
    held: Option<Res<'w, Held>>,
    pressed: Option<Res<'w, Pressed>>,
    boxes: Query<'w, 's, (Entity, &'static Carries, Has<crate::figure::Duffel>)>,
    things: Query<'w, 's, (Entity, &'static Holds)>,
    dragged: Query<'w, 's, (Entity, &'static Dragged)>,
    divers: Query<'w, 's, &'static Diver>,
    lifted: Query<'w, 's, &'static Lifted>,
    filming: Option<Res<'w, Filming>>,
    eyes: ResMut<'w, OwnEyes>,
}

/// What [`show`] keeps from frame to frame.
#[derive(Default)]
struct Kept {
    frame: u32,
    things: HashMap<String, Option<Prop>>,
    /// Vertices of the crowd and of the player.
    room: [usize; 2],
}

/// Poses everybody and writes the meshes.
fn show(
    mut commands: Commands,
    scene: Scene,
    mut people: Query<PersonRow, (Without<crate::wants::Inside>, Without<crate::wants::Unseen>)>,
    glances: Query<&Glance>,
    cars: Query<(&Body, Option<&Pedals>, Has<Cast>), Without<Drawn>>,
    loose: Query<(&Loose, &Transform, Has<Airborne>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn_on: Query<(&FigureMesh, &Mesh3d, &mut MeshTag)>,
    mut kept: Local<Kept>,
) {
    let Scene { town, clock, view, held, pressed, boxes, things: held_on, dragged, divers, lifted, filming, mut eyes } = scene;
    let filming = filming.map_or_else(default, |f| *f);
    let Kept { frame, things, room } = &mut *kept;
    *frame = frame.wrapping_add(1);
    let mut batches = room.map(Batch::with_room);
    let feet: Vec<(Entity, Vec3)> = people.iter().filter(|p| p.4.is_none()).map(|p| (p.0, p.1.at)).collect();
    // Who has their hands full, and who is pulled by which hands: hardly ever anybody.
    let mut loads: Vec<(Entity, Load)> = Vec::new();
    let mut pulled: Vec<(Entity, [Vec3; 2])> = Vec::new();
    for (who, d) in &dragged {
        if let (Ok(them), Ok(by)) = (people.get(who), people.get(d.by))
            && let Some(limp) = &them.3.figure.limp
            && by.4.is_none()
            && by.5.2.is_none()
            && bears(doing(*by.2, None))
        {
            let at = by.11.map_or(by.1.at, |t| t.translation);
            pulled.extend(by.3.figure.grips(at).map(|hands| (who, hands)));
            loads.push((d.by, Load::Body { middle: limp.middle(), hands: limp.hands(at) }));
        }
    }
    loads.extend(boxes.iter().map(|(e, c, duffel)| (e, if duffel { Load::Bag(*c) } else { Load::Box(*c) })));
    loads.extend(held_on.iter().map(|(e, h)| (e, Load::Thing(*h))));
    let mut bumpers: Option<Vec<Bumper>> = None;
    let mut near_cars: Vec<Bumper> = Vec::new();

    for (
        entity,
        body,
        act,
        mut drawn,
        seated,
        (rides, aim, afloat, posed),
        wields,
        stance,
        lies,
        muzzle,
        player,
        placed,
        (pastime, cast, cabin),
    ) in &mut people
    {
        // Not in a sequence's picture, and when it is over they go on as they were.
        if filming.hides(cast) {
            continue;
        }
        let Drawn { figure, owed, seed, target, .. } = &mut *drawn;
        let limp = *act == Act::Limp && seated.is_none();
        let at = figure.limp.as_ref().map_or(body.at, |l| l.middle());
        let to = at + Vec3::Y - view.eye;
        let away = to.length();
        let seen = away < BESIDE || away < GONE && to.dot(view.forward) > SIGHT * away;
        *owed += clock.dt;
        let every = if player || away < FAR {
            1
        } else if away < DIM {
            3
        } else if away < TINY {
            6
        } else {
            12
        };
        // The falling fall on when nobody looks, or they would do it in the player's face later.
        let falling = limp && away < DIM;
        if !(seen || falling) {
            *owed = owed.min(0.1);
            continue;
        }
        if (*frame).wrapping_add(*seed).is_multiple_of(every) {
            let car = seated.and_then(|s| cars.get(s.car).ok().map(|c| (s, c)));
            // Core places the transform where the body is by now, a part of a step after `Body`; there the cars are drawn too.
            let (stands, turn) = placed.map_or((body.at, Quat::from_rotation_y(body.yaw)), |t| (t.translation, t.rotation));
            let posed = posed.filter(|_| seated.is_none() && afloat.is_none() && matches!(*act, Act::Move | Act::Sit | Act::Talk));
            let sees = eyes.now.filter(|_| player);
            let seat = match (rides, car) {
                (Some(r), _) if seated.is_some() => Some(r.sat()),
                (_, Some((s, (_, pedals, _)))) if let Some(cabin) = cabin => {
                    let steers = || match &sees {
                        Some(own) => own.wheel.map_or(0.0, |w| w.1),
                        None => pedals.map_or(0.0, |p| p.steer) * LOCK,
                    };
                    Some(figure.in_cabin(stands, turn, (s.seat == 0).then(steers), cabin, sees.as_ref()))
                }
                (_, Some(_)) if let Some(sees) = &sees => Some(Seat::own_car(sees, figure.frame.size)),
                // Core puts `Body.at` of a seated person at the hips.
                (_, Some((s, (_, pedals, _)))) => Some(Seat::car(stands, turn, (s.seat == 0).then(|| pedals.map_or(0.0, |p| p.steer)))),
                _ if let Some(p) = posed => {
                    let to = |v: Vec3| stands + turn * v;
                    let (hands, feet) = (p.hands.map(|h| h.map(to)), p.feet.map(to));
                    Some(Seat { perch: p.perch, hips: to(p.hips), turn: turn * p.turn, hands, feet, lean: p.lean, bows: 0.0 })
                }
                _ if *act == Act::Sit => Some(Seat::bench(stands, body.yaw, figure.frame.size)),
                _ => None,
            };
            near_cars.clear();
            if limp {
                let all = bumpers.get_or_insert_with(|| {
                    // Whatever has a body and is no person is a car, and what is not in the picture is in nobody's way.
                    cars.iter()
                        .filter(|(b, _, cast)| b.half != Vec3::ZERO && !filming.hides(*cast))
                        .map(|(b, ..)| Bumper { at: b.at, yaw: b.yaw, half: b.half, velocity: b.velocity })
                        .collect()
                });
                near_cars.extend(all.iter().filter(|c| c.at.distance_squared(at) < 49.0));
            }
            let blow = matches!(act, Act::Punch(_) | Act::Swing(_));
            let target = blow.then(|| whom(entity, body, *target, clock.seconds, &feet)).flatten();
            let own = held.as_ref().filter(|_| player).map_or("", |h| h.weapon.as_str());
            let doing = doing(if posed.is_some() { Act::Sit } else { *act }, pastime.filter(|_| seated.is_none()).copied());
            // Somebody who is told to kneel goes down on both knees.
            let kneel = doing == Doing::HandsUp && stance.is_some_and(|s| s.crouch);
            let now = Now {
                at: stands,
                yaw: body.yaw,
                velocity: body.velocity,
                doing: if kneel { Doing::Kneel } else { doing },
                wields: wields.map_or(own, |w| w.0),
                crouch: !kneel && stance.map_or(player && pressed.as_ref().is_some_and(|p| p.is(Action::Crouch)), |s| s.crouch),
                lean: stance.map_or(0.0, |s| s.lean),
                seat,
                gun: aim.filter(|_| seated.is_some()).map(|a| (a.from + stands - body.at, a.way)),
                water: afloat.filter(|_| seated.is_none()).copied(),
                load: loads.iter().find(|l| l.0 == entity).map(|l| l.1),
                pulled: pulled.iter().find(|p| p.0 == entity).map(|p| p.1),
                target,
                own: sees,
                dt: std::mem::take(owed),
                solids: &town.solids,
                cars: &near_cars,
            };
            figure.rods = eyes.rods.filter(|_| player);
            figure.lifted = lifted.get(entity).ok().copied();
            let glance = glances.get(entity).ok().copied();
            figure.look_at(glance.map(|g| g.at), glance.map_or(0.0, |g| g.lag));
            figure.update(&now);
            // No seat of a car has room for a tank.
            if player && seated.is_some() {
                eyes.eye = figure.eye_from_the_seat();
            }
            let gear = divers.get(entity).ok().filter(|_| seated.is_none() || rides.is_some());
            figure.dives(gear.copied().unwrap_or_default());

            let lying = figure.limp.as_ref().map(|l| Lies { at: l.middle(), asleep: l.asleep });
            match (lies, lying) {
                (Some(mut old), Some(new)) => _ = old.set_if_neq(new),
                (None, Some(new)) => _ = commands.entity(entity).try_insert(new),
                (Some(_), None) => _ = commands.entity(entity).try_remove::<Lies>(),
                (None, None) => {}
            }
            match (muzzle, figure.muzzle().filter(|_| away < FAR)) {
                (Some(mut old), Some(new)) => *old = Muzzle(new),
                (None, Some(new)) => _ = commands.entity(entity).try_insert(Muzzle(new)),
                (Some(_), None) => _ = commands.entity(entity).try_remove::<Muzzle>(),
                (None, None) => {}
            }
        }
        if seen {
            figure.draw(away < FAR, &mut batches[usize::from(player)]);
        }
    }

    for (thing, at, flies) in &loose {
        if at.translation.distance_squared(view.eye) < FAR * FAR {
            let shape = things.entry(thing.0.clone()).or_insert_with(|| {
                Some(prop(&thing.0).unwrap_or_else(|| {
                    warn!("no shape for {:?}: it is drawn as a box", thing.0);
                    unknown()
                }))
            });
            if let Some(p) = shape.as_ref().filter(|_| flies) {
                batches[0].stiff(&p.shape, &Affine3A::from_scale_rotation_translation(Vec3::splat(1.3), at.rotation, at.translation));
            } else if let Some(p) = shape {
                let turn = Quat::from_rotation_y((clock.seconds % 6.0) as f32 * std::f32::consts::TAU / 6.0);
                let place = Affine3A::from_scale_rotation_translation(Vec3::splat(1.3), turn, at.translation + Vec3::Y * HOVER);
                batches[0].stiff(&p.shape, &place);
                batches[0].blob(at.translation + Vec3::Y * 0.028, Vec2::Y, Vec2::splat(0.28));
            }
        }
    }

    // A little more than now, so that the next frame need not grow it.
    *room = [0, 1].map(|i| batches[i].positions.len() * 9 / 8 + 64);
    for (which, on, mut tag) in &mut drawn_on {
        let player = *which == FigureMesh::Player;
        if player {
            // A camera behind them looks through them when it is near; from their own eyes their hands are always near.
            tag.set_if_neq(MeshTag::new(TAG_TINT | if eyes.now.is_some() { 0 } else { TAG_SEE_THROUGH } | 0xffffff));
        }
        let batch = std::mem::take(&mut batches[usize::from(player)]);
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}

/// The feet of the person a blow is for: whoever stands nearest to where it was aimed, or else right in front.
fn whom(me: Entity, body: &Body, aimed: Option<(Vec3, f64)>, now: f64, feet: &[(Entity, Vec3)]) -> Option<Vec3> {
    let ahead = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos());
    let (at, reach) = match aimed {
        Some((at, when)) if now - when < SWING_SECONDS => (at, 1.0),
        _ => (body.at + ahead * 1.0, 0.8),
    };
    let off = |p: Vec3| (p - at).with_y(0.0).length_squared();
    let near = feet.iter().filter(|(e, p)| *e != me && off(*p) < reach * reach && (p.y - body.at.y).abs() < 1.2);
    near.min_by(|a, b| off(a.1).total_cmp(&off(b.1))).map(|(_, p)| *p)
}
