//! The rescue services in the joined game: who phones, what their water does, and their stretcher, hose and cable as one sees them.
//! Their vehicles are cars like all others, and their crews people like all others.

use super::{scenes::Moves, shapes::dress};
use crate::{
    core::Between,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_army::wants::ArmyFront;
use oc_bodywork::{BOOT, BOOT_RIGHT, wants::OpenPanel};
use oc_contract::{Body, Clock, Dead, Phase};
use oc_figures::{
    body, eyes,
    looks::{Kind, Looks},
    more::Frames,
    plugin::Drawn as Figure,
};
use oc_rescue::{
    shapes::{self, Block},
    wants::{self as rescue, Bar, Kneels, Lifts, Loads, Nozzle, Stretcher, Stuff},
    wrap,
};
use std::f32::consts::FRAC_PI_2;
use {
    oc_combat::wants as combat,
    oc_figures::wants as figures,
    oc_missions::wants as missions,
    oc_people::wants as people,
    oc_sound::wants::{Hum, RadioNews},
    oc_vehicles::wants as vehicles,
};

pub struct RescueJoin;
impl Plugin for RescueJoin {
    fn build(&self, app: &mut App) {
        // The city has a fire engine of its own now, the missions need not send one.
        app.insert_resource(missions::FireServiceElsewhere(true))
            .add_systems(Update, (calls, water, aside, fetched, news, fronts, bodies, knees, hiss, rear, over).in_set(Between::Begin))
            .add_systems(Update, ((dress_up, ease, stand).chain(), bars).in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

// ---- to and from the others ---------------------------------------------------------------------------------------------

/// Whoever phones about an attack tells of those who lie there as well.
fn calls(
    mut seen: MessageReader<people::Witnessed>,
    mut stopped: MessageReader<people::CallStopped>,
    mut phoned: MessageWriter<rescue::Phoned>,
    mut hung_up: MessageWriter<rescue::PhoneStopped>,
) {
    phoned.write_batch(seen.read().map(|w| rescue::Phoned { who: w.who, at: w.crime.at, in_seconds: w.calls_in_seconds }));
    hung_up.write_batch(stopped.read().map(|s| rescue::PhoneStopped { who: s.who }));
}

/// Their water puts fires out and pushes people over.
fn water(
    mut poured: MessageReader<rescue::Water>,
    mut pushed: MessageReader<rescue::Shove>,
    mut douse: MessageWriter<missions::Douse>,
    mut shove: MessageWriter<vehicles::Shove>,
) {
    douse.write_batch(poured.read().map(|w| missions::Douse { car: w.car, seconds: w.seconds, out: false }));
    shove.write_batch(pushed.read().map(|s| vehicles::Shove { who: s.who, change: s.change, spin: 0.0 }));
}

/// Nobody stays where the cable of the tow truck is.
fn aside(mut asked: MessageReader<rescue::StepAside>, mut tell: MessageWriter<people::StepAside>) {
    tell.write_batch(asked.read().map(|a| people::StepAside { from: a.from, to: a.to }));
}

/// What a tow truck comes for is not tidied away before it is there.
fn fetched(mut coming: MessageReader<rescue::Fetches>, mut tell: MessageWriter<vehicles::Fetched>) {
    tell.write_batch(coming.read().map(|f| vehicles::Fetched { car: f.car }));
}

fn news(mut told: MessageReader<rescue::News>, mut tell: MessageWriter<RadioNews>) {
    tell.write_batch(told.read().map(|n| RadioNews { station: "low-tide".into(), text: n.0.clone() }));
}

fn fronts(army: Res<ArmyFront>, mut ours: ResMut<rescue::Fronts>) {
    if army.is_changed() {
        ours.0.clone_from(&army.0);
    }
}

/// A body slides away from where it was hit: the medics go to where one sees it.
fn bodies(
    mut commands: Commands,
    lying: Query<(Entity, &figures::Lies), (With<Dead>, Or<(Changed<figures::Lies>, Added<Dead>)>)>,
    mut up: RemovedComponents<figures::Lies>,
) {
    for who in up.read() {
        if let Ok(mut who) = commands.get_entity(who) {
            who.try_remove::<rescue::Lies>();
        }
    }
    for (who, lies) in &lying {
        commands.entity(who).try_insert(rescue::Lies(lies.at));
    }
}

/// The doors of an ambulance stand open while its stretcher is out.
fn rear(mut asked: MessageReader<rescue::HoldRear>, mut open: MessageWriter<OpenPanel>) {
    open.write_batch(asked.read().flat_map(|a| [BOOT, BOOT_RIGHT].map(|slot| OpenPanel { car: a.car, slot, seconds: 0.5 })));
}

/// Where the hips are of whoever lies on the stretcher, in its frame.
const HIPS: Vec3 = Vec3::new(0.0, 0.96, 0.04);

/// Whoever is lifted onto a stretcher goes from the ground to it.
fn over(mut commands: Commands, beds: Query<(&Body, &Lifts)>, lifted: Query<Entity, With<figures::Lifted>>) {
    for who in &lifted {
        if !beds.iter().any(|b| b.1.who == who) {
            commands.entity(who).try_remove::<figures::Lifted>();
        }
    }
    for (bed, lifts) in &beds {
        let turn = Quat::from_rotation_y(bed.yaw);
        let lies = figures::Lifted { hips: bed.at + turn * HIPS, turn: turn * Quat::from_rotation_x(-FRAC_PI_2), share: lifts.share };
        if let Ok(mut who) = commands.get_entity(lifts.who) {
            who.try_insert(lies);
        }
    }
}

fn knees(mut commands: Commands, down: Query<Entity, Added<Kneels>>, mut up: RemovedComponents<Kneels>) {
    for who in up.read() {
        if let Ok(mut who) = commands.get_entity(who) {
            who.try_remove::<(figures::Stance, combat::Kneels)>();
        }
    }
    for who in &down {
        commands.entity(who).try_insert((figures::Stance { crouch: true, lean: 0.0 }, combat::Kneels));
    }
}

/// One hears the water while it runs.
fn hiss(mut commands: Commands, nozzles: Query<(Entity, &Nozzle), Changed<Nozzle>>) {
    for (e, nozzle) in &nozzles {
        if nozzle.open {
            commands.entity(e).try_insert(Hum { sound: "hose", volume: 1.0, pitch: 1.0 });
        } else {
            commands.entity(e).try_remove::<Hum>();
        }
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

const WHITE: u32 = TAG_TINT | 0xff_ffff;

fn colour(of: Stuff) -> u32 {
    match of {
        Stuff::Hose => 0x9a_3b2c,
        Stuff::Water => 0xcf_e8f4,
        Stuff::Cable => 0x3a_3c40,
    }
}

fn boxes<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    for b in blocks {
        out.block(b.at, b.size, Paint::new(b.colour, Layer::Plain));
    }
    out.finish()
}
const UNIT: Block = Block { at: Vec3::ZERO, size: Vec3::ONE, colour: 0xff_ffff };

/// How far the head end of the stretcher is up with somebody alive on it, in degrees.
const RAISED: f32 = 20.0;
/// The blanket ends at this height of somebody who stands and is 1 large: under the shoulders.
const CHEST: f32 = 1.24;

/// Whoever lies on a stretcher as they look, as far as the blanket leaves them free, in the frame of the stretcher.
struct Abed {
    faces: Vec<([(Vec3, Vec3, Vec2); 3], Paint)>,
    /// From the frame of somebody who stands.
    turn: Quat,
    from: Vec3,
    /// How long they are from the blanket's edge to the top of their hair.
    long: f32,
    /// Where the blanket begins, how high they are there, and how wide to each side.
    edge: f32,
    high: f32,
    wide: f32,
}
impl Abed {
    fn new(mut looks: Looks) -> Self {
        // The medics took off what hides the face or would be under the back.
        (looks.hat, looks.goggles, looks.extra, looks.more.mask) = (None, None, None, None);
        looks.glasses = None;
        looks.more.frames = looks.more.frames.filter(|f| !matches!(f.0, Frames::Dark | Frames::Wide));
        let shape = body::near(&looks);
        let cut = CHEST * looks.size;
        let turn = Quat::from_rotation_x((RAISED - 90.0).to_radians());
        let faces = || shape.faces.iter().map(|f| f.map(usize::from)).filter(|f| f.iter().any(|i| shape.verts[*i].at.y > cut));
        // Long hair does not hang through what they lie on.
        let laid = |at: Vec3| turn * Vec3::new(at.x, at.y - cut, at.z.max(-0.17 * looks.size));
        let mut at: Vec<Vec3> = shape.verts.iter().map(|v| laid(v.at.into())).collect();
        let (top, long) = faces().flatten().fold((0.0f32, 0.0f32), |(z, y), i| (z.min(at[i].z), y.max(shape.verts[i].at.y - cut)));
        let edge = -0.95 - top;
        let from = Vec3::new(0.0, 0.98, edge);
        at.iter_mut().for_each(|p| *p += from);
        // Awake, but weak: the lids are half down.
        let mut uvs = vec![Vec2::ZERO; at.len()];
        eyes::corners(&shape, 1.0).for_each(|(i, uv)| uvs[i] = uv.into());
        let (mut high, mut wide) = (0.95f32, 0.25f32);
        for f in faces() {
            for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (at[f[a]], at[f[b]])) {
                let over = |p: Vec3| p.z >= edge;
                let there = if over(a) != over(b) { Some(a.lerp(b, (edge - a.z) / (b.z - a.z))) } else { None };
                for p in there.into_iter().chain(Some(a).filter(|a| over(*a))) {
                    (high, wide) = (high.max(p.y + 0.015), wide.max(p.x.abs() + 0.012));
                }
            }
        }
        let corner = |i: usize| (at[i], turn * Vec3::from(shape.verts[i].normal), uvs[i]);
        let paint = |i: usize| {
            let [r, g, b, code] = shape.verts[i].colour;
            Paint { colour: [r, g, b], ..Paint::new(0, Layer::Plain) }.code(code)
        };
        let faces = faces().map(|f| (f.map(corner), paint(f[0]))).collect();
        Self { faces, turn, from, long, edge, high, wide }
    }

    fn drawn(&self) -> (Mesh, Aabb) {
        let mut out = Builder::default();
        let flat = shapes::STRETCHER.iter().filter(|b| **b != shapes::PILLOW);
        for b in flat.chain(&shapes::blanket(self.edge, self.high, self.wide)) {
            out.block(b.at, b.size, Paint::new(b.colour, Layer::Plain));
        }
        // The raised end behind their back, and a pillow on it.
        let sheet = Paint::new(shapes::SHEET, Layer::Plain);
        let mut behind = |middle: Vec3, half: Vec3| {
            out.cuboid(self.from + self.turn * middle, half, Mat3::from_quat(self.turn), 63, sheet, sheet);
        };
        behind(Vec3::new(0.0, self.long / 2.0, -0.165), Vec3::new(0.27, self.long / 2.0, 0.04));
        behind(Vec3::new(0.0, self.long - 0.16, -0.10), Vec3::new(0.2, 0.13, 0.03));
        for (corners, paint) in &self.faces {
            out.rounded(*corners, *paint);
        }
        out.finish()
    }
}

/// What whoever lies on a stretcher looks like, where they are not here to be looked at: on a friend's stretcher.
#[derive(Component, Clone, Copy)]
pub struct LaidLooks(pub Looks);

/// The stretcher with this one on it, made while they are still there to be looked at.
#[derive(Component)]
struct Laid(Drawn);

/// The four shapes that are always the same, made when the first is needed.
struct Shapes {
    empty: Drawn,
    /// With somebody dead on it.
    covered: Drawn,
    nozzle: Drawn,
    bar: Drawn,
}

/// New things get their shape, and the stretcher another when somebody lies on it.
fn dress_up(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Option<Shapes>>,
    beds: Query<(Entity, &Stretcher, Option<&Laid>, Option<&LaidLooks>), Changed<Stretcher>>,
    people: Query<&Figure>,
    nozzles: Query<Entity, Added<Nozzle>>,
    bars: Query<(Entity, &Bar), Added<Bar>>,
) {
    if beds.is_empty() && nozzles.is_empty() && bars.is_empty() {
        return;
    }
    let shapes = made.get_or_insert_with(|| {
        let mut one = |blocks: &[Block]| dress(&stage, &mut meshes, boxes(blocks));
        let covered: Vec<Block> = shapes::STRETCHER.iter().chain(&shapes::COVERED).copied().collect();
        Shapes { empty: one(&shapes::STRETCHER), covered: one(&covered), nozzle: one(&shapes::NOZZLE), bar: one(&[UNIT]) }
    });
    for (e, bed, laid, told) in &beds {
        let mut drawn = if bed.loaded { shapes.covered.clone() } else { shapes.empty.clone() };
        if (bed.who.is_some() || told.is_some()) && !bed.covered {
            let laid = laid.map(|l| l.0.clone()).unwrap_or_else(|| {
                let seen = bed.who.and_then(|who| people.get(who).ok()).map(|f| *f.looks());
                let looks = seen.or(told.map(|t| t.0)).unwrap_or_else(|| Looks::new(Kind::Civilian, 0));
                dress(&stage, &mut meshes, Abed::new(looks).drawn())
            });
            if bed.loaded {
                drawn = laid;
            } else {
                commands.entity(e).try_insert(Laid(laid));
            }
        }
        commands.entity(e).try_insert((drawn, MeshTag::new(WHITE)));
        commands.entity(e).try_insert_if_new((Transform::default(), Visibility::Hidden));
    }
    for e in &nozzles {
        commands.entity(e).try_insert((shapes.nozzle.clone(), MeshTag::new(WHITE), Transform::default(), Visibility::Hidden));
    }
    for (e, bar) in &bars {
        let tag = MeshTag::new(TAG_TINT | colour(bar.of));
        commands.entity(e).try_insert((shapes.bar.clone(), tag, Transform::default(), Visibility::Hidden, Moves));
    }
}

/// A stretcher that is put where it is needed is pushed there and does not jump.
#[derive(Component)]
struct Eases {
    was: (Vec3, f32),
    /// How far it still is from its place.
    off: (Vec3, f32),
}
/// Whoever runs with it is slower than this, m/s; what goes further at once is a jump.
const ROLLS: f32 = 7.0;
/// Further than this it is a new place for good.
const ELSEWHERE: f32 = 4.0;

fn ease(mut commands: Commands, clock: Res<Clock>, mut beds: Query<(Entity, &Body, Option<&mut Eases>), With<Stretcher>>) {
    for (e, body, eases) in &mut beds {
        let Some(mut eases) = eases else {
            commands.entity(e).try_insert(Eases { was: (body.at, body.yaw), off: (Vec3::ZERO, 0.0) });
            continue;
        };
        let (moved, turned) = (eases.was.0 - body.at, wrap(eases.was.1 - body.yaw));
        eases.was = (body.at, body.yaw);
        if moved.length() > ROLLS * clock.dt + 0.05 || turned.abs() > 0.3 {
            eases.off.0 += moved;
            eases.off.1 = wrap(eases.off.1 + turned);
        }
        if eases.off.0.length() > ELSEWHERE {
            eases.off = default();
        }
        let left = (-5.0 * clock.dt).exp();
        eases.off.0 *= left;
        eases.off.1 *= left;
    }
}

type Thing = (&'static Body, Option<&'static Nozzle>, Option<&'static Loads>, Option<&'static Eases>);

/// They are drawn where they are; hidden until then, so that nothing flashes up in the middle of the city.
fn stand(mut things: Query<(Thing, &mut Transform, &mut Visibility), Or<(With<Stretcher>, With<Nozzle>)>>) {
    for ((body, nozzle, loads, eases), mut at, mut visible) in &mut things {
        let (off, askew) = eases.map_or_else(default, |e| e.off);
        let (place, yaw) = loads.map_or((body.at + off, body.yaw + askew), |l| (l.at, l.yaw));
        let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-nozzle.map_or(0.0, |n| n.up));
        at.set_if_neq(Transform::from_translation(place).with_rotation(turn));
        visible.set_if_neq(Visibility::Visible);
    }
}

/// The unit box between the two ends of a bar; none when it has no length.
fn along(bar: &Bar) -> Option<Transform> {
    let way = bar.to - bar.from;
    let long = way.length();
    (long > 0.02).then(|| Transform {
        translation: bar.from + way / 2.0,
        rotation: Quat::from_rotation_arc(Vec3::Z, way / long),
        scale: Vec3::new(bar.thick, bar.thick, long),
    })
}
fn bars(mut bars: Query<(&Bar, &mut Transform, &mut Visibility), Or<(Changed<Bar>, Added<Transform>)>>) {
    for (bar, mut at, mut visible) in &mut bars {
        match along(bar) {
            Some(place) => {
                *at = place;
                visible.set_if_neq(Visibility::Visible);
            }
            None => _ = visible.set_if_neq(Visibility::Hidden),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::CARS;
    use oc_combat::trace::{Car, Pose, Scene, Someone, Struck};
    use oc_rescue::service::KINDS;

    #[test]
    fn their_vehicles_are_in_the_fleet_and_as_large_as_they_think() {
        for kind in &KINDS {
            assert!(CARS.contains(&kind.model), "{}", kind.model);
            let facts = oc_vehicles::facts::of(kind.model);
            assert_eq!(facts.id, kind.model);
            let half = Vec2::new(facts.size.x, facts.size.z) / 2.0;
            assert!((half - kind.half).abs().max_element() < 0.03, "{}: {half}", kind.model);
            assert!(facts.seats.len() >= kind.crew as usize, "{}", kind.model);
        }
    }

    #[test]
    fn a_bar_reaches_from_one_end_to_the_other() {
        let bar = Bar { from: Vec3::new(3.0, 1.0, -2.0), to: Vec3::new(3.0, 4.0, 2.0), thick: 0.1, of: Stuff::Water };
        let at = along(&bar).unwrap();
        let ends = [at.transform_point(Vec3::Z * -0.5), at.transform_point(Vec3::Z * 0.5)];
        assert!(ends[0].distance(bar.from) < 1e-3 && ends[1].distance(bar.to) < 1e-3, "{ends:?}");
        assert!(along(&Bar { to: bar.from, ..bar }).is_none());
    }

    /// The patient was a blanket with a white block for a head.
    #[test]
    fn whoever_lies_on_the_stretcher_has_their_own_face_and_the_blanket_ends_at_the_chest() {
        let mut wrong = vec![];
        for (kind, seed) in Kind::ALL.into_iter().flat_map(|k| (0..40).map(move |s| (k, s))) {
            let looks = Looks::new(kind, seed);
            let abed = Abed::new(looks);
            let mut say = |good: bool, what: &str, at: Vec3| {
                if !good {
                    wrong.push(format!("{kind:?} {seed}: {what} at {at:.2}, edge {:.2}, {:.2} high", abed.edge, abed.high));
                }
            };
            let blanket = shapes::blanket(abed.edge, abed.high, abed.wide);
            let under = |p: Vec3| {
                // On the mattress, or in the blanket.
                p.y < 0.85 || blanket.iter().any(|b| ((p - b.at).abs() - b.size / 2.0).max_element() < 0.002)
            };
            let of = |colour: u32| {
                let is = move |p: &Paint| p.code == PLAIN && p.colour == rgb(colour);
                abed.faces.iter().filter(move |f| is(&f.1)).flat_map(|f| f.0.map(|c| c.0))
            };
            let eyes: Vec<Vec3> = abed.faces.iter().filter(|f| f.1.code == EYE).flat_map(|f| f.0.map(|c| c.0)).collect();
            say(eyes.len() >= 12, "not two eyes", Vec3::ZERO);
            for p in eyes {
                say(p.z < abed.edge - 0.25 && p.y > abed.high, "the blanket near an eye", p);
            }
            let skin = of(looks.skin).filter(|p| p.z < abed.edge - 0.25).count();
            say(skin > 20, "no skin of theirs", Vec3::ZERO);
            let bald = looks.cut == oc_figures::looks::Cut::Bald;
            // Cropped hair is a little lighter than long hair.
            let hair = of(looks.hair).chain(of(oc_figures::sculpt::shade(looks.hair, 1.15))).filter(|p| p.z < abed.edge - 0.3).count();
            say(bald || hair > 6, "no hair of theirs", Vec3::ZERO);
            for (corners, _) in &abed.faces {
                let at = corners.map(|c| c.0);
                for p in at.into_iter().chain([(0, 1), (1, 2), (2, 0)].map(|(a, b)| at[a].midpoint(at[b]))) {
                    say(p.z < abed.edge || under(p), "something sticks out of the blanket", p);
                    say(p.z > -shapes::HALF && p.x.abs() < 0.36 && p.y < 1.45, "beside the stretcher", p);
                }
            }
            say(abed.high < 1.24 && abed.wide < 0.33, "a mountain of a blanket", Vec3::new(abed.wide, abed.high, abed.edge));
            let (_, bounds) = abed.drawn();
            say(bounds.min().z > -shapes::HALF - 0.03 && bounds.max().z < shapes::HALF, "too long", bounds.min().into());
        }
        assert!(wrong.is_empty(), "{} faults: {:#?}", wrong.len(), &wrong[..wrong.len().min(40)]);
    }

    /// A shot from every side at the head and at the chest of a medic as they are drawn, standing and on their knees.
    #[test]
    fn a_medic_is_hit_where_one_sees_them() {
        use oc_figures::{
            acts::Doing,
            figure::{Figure, Now},
            looks::{Kind, Looks},
            sculpt::Batch,
        };
        let solids = oc_city::collide::World::default();
        let mut missed = vec![];
        for (kind, seed) in [Kind::Medic, Kind::Firefighter, Kind::Civilian].into_iter().flat_map(|k| (0..8).map(move |s| (k, s))) {
            for crouch in [false, true] {
                let mut figure = Figure::new(Looks::new(kind, seed), 0.0);
                let doing = if crouch { Doing::Talk } else { Doing::Move };
                let now = Now {
                    at: Vec3::ZERO,
                    yaw: 0.0,
                    velocity: Vec3::ZERO,
                    doing,
                    wields: "",
                    crouch,
                    lean: 0.0,
                    seat: None,
                    gun: None,
                    water: None,
                    load: None,
                    pulled: None,
                    target: None,
                    own: None,
                    dt: 1.0 / 60.0,
                    solids: &solids,
                    cars: &[],
                };
                (0..60).for_each(|_| figure.update(&now));
                let mut drawn = Batch::default();
                figure.draw(true, &mut drawn);
                let top = drawn.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
                let middle = |low: f32, high: f32| {
                    let part = drawn.positions.iter().map(|p| Vec3::from(*p)).filter(|p| (low..high).contains(&p.y));
                    let (sum, n) = part.fold((Vec3::ZERO, 0.0), |(sum, n), p| (sum + p, n + 1.0));
                    sum / n
                };
                let pose = if crouch { Pose::Kneeling } else { Pose::Standing };
                let someone = Someone { id: 1, at: Vec3::ZERO, yaw: 0.0, pose, car: None };
                let scene = Scene { solids: &solids, people: &[someone], cars: &[] };
                for to in [middle(top - 0.22, top + 0.01), middle(top - 0.6, top - 0.4)] {
                    for n in 0..12 {
                        let from = Quat::from_rotation_y(n as f32 * std::f32::consts::TAU / 12.0) * Vec3::Z * 6.0 + Vec3::Y * 1.45;
                        let hit = scene.shoot(&[], from, (to - from).normalize(), 40.0);
                        if !matches!(hit.what, Struck::Person(1, _)) {
                            missed.push(format!("{kind:?} {seed}, crouches {crouch}: from {from:.1} at {to:.2}"));
                        }
                    }
                }
            }
        }
        assert!(missed.is_empty(), "{} shots went past them: {missed:#?}", missed.len());
    }

    #[test]
    fn whoever_kneels_is_low_for_the_eye_and_for_a_bullet_until_they_get_up() {
        let mut app = App::new();
        app.add_systems(Update, knees);
        let medic = app.world_mut().spawn(Kneels).id();
        app.update();
        let low = |app: &App| (app.world().get::<figures::Stance>(medic).is_some(), app.world().get::<combat::Kneels>(medic).is_some());
        assert_eq!(low(&app), (true, true));
        app.world_mut().entity_mut(medic).remove::<Kneels>();
        app.update();
        assert_eq!(low(&app), (false, false));
    }

    /// The driver of an ambulance sat behind metal, and a shot at them hit the car.
    #[test]
    fn whoever_sits_in_one_of_their_vehicles_is_hit_through_the_windows() {
        let solids = oc_city::collide::World::default();
        for kind in &KINDS {
            let facts = oc_vehicles::facts::of(kind.model);
            let middle = Vec3::Z * (facts.z[0] + facts.z[1]) / 2.0;
            let car = Car { id: 9, at: Vec3::ZERO, yaw: 0.0, half: facts.size / 2.0, doors: Default::default() };
            let seats: Vec<Vec3> = facts.seats.iter().take(kind.crew as usize).map(|s| *s - middle).collect();
            let sits = |(i, hips): (usize, &Vec3)| Someone {
                id: i,
                at: car.at,
                yaw: 0.0,
                pose: Pose::Seat(car.hips(i as u8, *hips)),
                car: Some(9),
            };
            let people: Vec<_> = seats.iter().enumerate().map(sits).collect();
            let scene = Scene { solids: &solids, people: &people, cars: &[car] };
            for (i, hips) in seats.iter().enumerate() {
                let head = *hips + Vec3::Y * 0.68;
                for from in [Vec3::new(hips.x.signum() * 7.0, 1.5, hips.z + 0.5), Vec3::new(hips.x * 1.5, 1.5, car.half.z + 8.0)] {
                    let hit = scene.shoot(&[], from, (head - from).normalize(), 40.0);
                    let right = matches!(hit.what, Struck::Person(who, _) if who == i) && hit.through == Some(9);
                    assert!(right, "{}, seat {i}, from {from}: {hit:?}", kind.model);
                }
            }
        }
    }
}
