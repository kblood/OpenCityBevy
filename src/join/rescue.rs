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
use oc_contract::{Body, Dead, Phase};
use oc_rescue::{
    shapes::{self, Block},
    wants::{self as rescue, Bar, Kneels, Nozzle, Stretcher, Stuff},
};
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
            .add_systems(Update, (calls, water, aside, fetched, news, fronts, bodies, knees, hiss).in_set(Between::Begin))
            .add_systems(Update, ((dress_up, stand).chain(), bars).in_set(Phase::Show).run_if(resource_exists::<Stage>));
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

/// The four shapes, made when the first is needed.
struct Shapes {
    empty: Drawn,
    loaded: Drawn,
    nozzle: Drawn,
    bar: Drawn,
}

/// New things get their shape, and the stretcher another when somebody lies on it.
fn dress_up(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Option<Shapes>>,
    beds: Query<(Entity, &Stretcher), Changed<Stretcher>>,
    nozzles: Query<Entity, Added<Nozzle>>,
    bars: Query<(Entity, &Bar), Added<Bar>>,
) {
    if beds.is_empty() && nozzles.is_empty() && bars.is_empty() {
        return;
    }
    let shapes = made.get_or_insert_with(|| {
        let mut one = |blocks: &[Block]| dress(&stage, &mut meshes, boxes(blocks));
        let loaded: Vec<Block> = shapes::STRETCHER.iter().chain(&shapes::PATIENT).copied().collect();
        Shapes { empty: one(&shapes::STRETCHER), loaded: one(&loaded), nozzle: one(&shapes::NOZZLE), bar: one(&[UNIT]) }
    });
    for (e, bed) in &beds {
        let drawn = if bed.loaded { &shapes.loaded } else { &shapes.empty };
        commands.entity(e).try_insert((drawn.clone(), MeshTag::new(WHITE)));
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

/// They are drawn where they are; hidden until then, so that nothing flashes up in the middle of the city.
fn stand(mut things: Query<(&Body, Option<&Nozzle>, &mut Transform, &mut Visibility), Or<(With<Stretcher>, With<Nozzle>)>>) {
    for (body, nozzle, mut at, mut visible) in &mut things {
        let turn = Quat::from_rotation_y(body.yaw) * Quat::from_rotation_x(-nozzle.map_or(0.0, |n| n.up));
        at.set_if_neq(Transform::from_translation(body.at).with_rotation(turn));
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
            let car = Car { id: 9, at: Vec3::ZERO, yaw: 0.0, half: facts.size / 2.0 };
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
