//! Draw pilots for aircraft whose occupants are implicit in air traffic, aircraft units or a film.
use crate::{
    cab::deck,
    glass::{DARK, reach},
    look::TAG_TINT,
    stage::Stage,
};
use bevy::{mesh::MeshTag, prelude::*, transform::TransformSystems};
use oc_air::{
    plugin::{Aircraft, Hangar, Visitor},
    spec::IDS,
};
use oc_army::wants::Gunship;
use oc_contract::{Cast, Filming, Vehicle, View};
use oc_figures::{
    looks::{Kind, Looks, Top},
    plugin::seated_mesh,
};
use oc_hud::wants::Settings;
use oc_police::wants::{HELICOPTER_MODEL, Helicopter};

const ARMY_SEAT: Vec3 = Vec3::new(0.0, 1.55, 0.85);
const FIT: f32 = 0.92;
const POLICE: usize = IDS.len();
const ARMY: usize = POLICE + 1;

pub(crate) struct PilotsPlugin;
impl Plugin for PilotsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, show.before(TransformSystems::Propagate).run_if(resource_exists::<Stage>));
    }
}

#[derive(Component)]
#[component(storage = "SparseSet")]
struct PilotOn(Entity);

#[derive(Component)]
#[component(storage = "SparseSet")]
pub(crate) struct PilotHead(pub Vec3);

type Airframes<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static Visibility,
        Option<&'static PilotOn>,
        (Option<&'static Visitor>, Option<&'static Aircraft>, Option<&'static Vehicle>, Has<Cast>),
        (Option<&'static Helicopter>, Option<&'static Gunship>),
    ),
    Or<(With<Visitor>, With<Aircraft>, With<Helicopter>, With<Gunship>)>,
>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Crew {
    Visitor(usize),
    Film(usize),
    Police,
    Army,
}

impl Crew {
    fn film(a: &Aircraft, v: &Vehicle, cast: bool, filming: bool) -> Option<Self> {
        (cast && filming && a.craft.engine && v.shape > 0.0 && v.seats[0].is_none()).then_some(Self::Film(a.kind))
    }

    fn police(h: &Helicopter) -> Option<Self> {
        (h.turns && !h.wreck).then_some(Self::Police)
    }

    fn army(h: &Gunship) -> Option<Self> {
        (h.rotor > 0.0 && !h.wreck).then_some(Self::Army)
    }

    fn kind(self) -> Option<usize> {
        match self {
            Self::Visitor(kind) | Self::Film(kind) => Some(kind),
            Self::Police => IDS.iter().position(|id| *id == HELICOPTER_MODEL),
            Self::Army => None,
        }
    }

    fn seat(self, hangar: &Hangar) -> Transform {
        let Some(kind) = self.kind() else {
            return Transform::from_translation(ARMY_SEAT).with_scale(Vec3::splat(FIT * 0.9));
        };
        let model = &hangar.0[kind].spec;
        let seat = &model.seats[0];
        // The Courier's side pane starts higher up the pilot's seat back.
        let lift = if model.id == "courier_twin" { 0.12 } else { 0.0 };
        Transform::from_translation(seat.at + Vec3::Y * lift).with_rotation(Quat::from_rotation_y(seat.yaw)).with_scale(Vec3::splat(FIT))
    }

    fn figure(self, hangar: &Hangar, seat: &Transform) -> (Mesh, Vec3) {
        let mut looks = Looks::new(if matches!(self, Self::Police | Self::Army) { Kind::Officer } else { Kind::Civilian }, 7);
        let hands = if let Some(kind) = self.kind() {
            let from = Vec3::Y * (seat.translation.y - hangar.0[kind].spec.seats[0].at.y);
            deck::hands(kind, &default()).map(|h| (h - from) / FIT)
        } else {
            (looks.top, looks.cloth, looks.leg_cloth, looks.hat) = (Top::Jacket, 0x7d8266, 0x535744, None);
            [Vec3::new(0.12, 0.3, 0.44), Vec3::new(-0.12, 0.3, 0.44)]
        };
        seated_mesh(looks, hands)
    }

    fn cache_index(self) -> usize {
        match self {
            Self::Visitor(kind) | Self::Film(kind) => kind,
            Self::Police => POLICE,
            Self::Army => ARMY,
        }
    }
}

fn nearby(transform: &Transform, seat: &Transform, eye: Vec3, quality: usize) -> bool {
    transform.transform_point(seat.translation).distance_squared(eye) <= (reach(quality) * DARK).powi(2)
}

fn show(
    mut commands: Commands,
    (stage, hangar, view, settings, film): (Res<Stage>, Res<Hangar>, Res<View>, Res<Settings>, Option<Res<Filming>>),
    airframes: Airframes,
    mut meshes: ResMut<Assets<Mesh>>,
    mut figures: Local<[Option<(Handle<Mesh>, Vec3)>; ARMY + 1]>,
) {
    let film = film.map_or_else(default, |f| *f);
    for (entity, frame, visible, old, (visitor, aircraft, vehicle, cast), (police, army)) in &airframes {
        let crew = if film.hides(cast) || *visible == Visibility::Hidden {
            None
        } else if let Some(visitor) = visitor {
            visitor.has_pilot().then_some(Crew::Visitor(visitor.kind))
        } else if let Some((a, v)) = aircraft.zip(vehicle) {
            Crew::film(a, v, cast, film.on)
        } else {
            police.and_then(Crew::police).or_else(|| army.and_then(Crew::army))
        };
        let near = crew.map(|crew| (crew, crew.seat(&hangar))).filter(|(_, seat)| nearby(frame, seat, view.eye, settings.quality));
        match (old, near) {
            (Some(old), None) => {
                commands.entity(old.0).try_despawn();
                commands.entity(entity).try_remove::<PilotOn>();
            }
            (None, Some((crew, seat))) => {
                let (mesh, head) = figures[crew.cache_index()].get_or_insert_with(|| {
                    let (mesh, head) = crew.figure(&hangar, &seat);
                    (meshes.add(mesh), head)
                });
                let pilot = commands
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(stage.retro.clone()),
                        MeshTag::new(TAG_TINT | 0xff_ffff),
                        seat,
                        Visibility::Inherited,
                        ChildOf(entity),
                        PilotHead(*head),
                    ))
                    .id();
                commands.entity(entity).try_insert(PilotOn(pilot));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_air::{
        flight::Craft,
        shape::Part,
        traffic::{Flight, Point},
    };
    use std::path::Path;

    fn hangar() -> Hangar {
        Hangar::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/aircraft"))
    }

    fn visitor(hangar: &Hangar, kind: usize) -> Visitor {
        let way = [Vec3::ZERO, Vec3::Z * 300.0].map(|at| Point { at, speed: 6.0, stay: 0.0 });
        Visitor { kind, paint: 0xff_ffff, flight: Flight::new(&hangar.0[kind].spec, way.to_vec()), moving: default() }
    }

    #[test]
    fn visibility_reaches_25_and_40_metres_even_when_the_airframe_is_banked() {
        let frame = Transform::from_xyz(50.0, 100.0, -20.0).with_rotation(Quat::from_rotation_z(0.7));
        let seat = Transform::from_xyz(0.32, 1.0, 0.5);
        let at = frame.transform_point(seat.translation);
        for (quality, distance) in [(0, 25.0), (1, 40.0), (2, 40.0)] {
            assert!(nearby(&frame, &seat, at + Vec3::X * distance, quality));
            assert!(!nearby(&frame, &seat, at + Vec3::X * (distance * DARK + 1.0), quality));
        }
    }

    #[test]
    fn visitor_gets_one_render_child_then_loses_it_when_the_aircraft_changes_hands() {
        let hangar = hangar();
        let mut app = App::new();
        app.insert_resource(hangar.clone())
            .init_resource::<Stage>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<View>()
            .init_resource::<Settings>()
            .add_plugins(PilotsPlugin);
        let visitor = visitor(&hangar, 0);
        let craft = visitor.flight.craft();
        let parent = app.world_mut().spawn((visitor, Transform::IDENTITY, Visibility::Visible)).id();
        app.update();
        let child = app.world().get::<PilotOn>(parent).unwrap().0;
        assert!(app.world().get::<PilotHead>(child).is_some());
        assert!(app.world().get::<ChildOf>(child).is_some_and(|p| p.parent() == parent));
        app.update();
        assert_eq!(app.world().get::<PilotOn>(parent).unwrap().0, child);
        app.world_mut().entity_mut(parent).remove::<Visitor>().insert(Aircraft::new(0, craft).bundle(
            &hangar,
            0xff_ffff,
            oc_contract::Keeper::Player,
        ));
        app.update();
        assert!(app.world().get::<PilotOn>(parent).is_none());
        assert!(app.world().get_entity(child).is_err());
    }

    #[test]
    fn a_parked_visitor_has_no_pilot_even_before_it_can_be_taken() {
        let hangar = hangar();
        for kind in [0, 2] {
            let at = Vec3::ZERO;
            let way = vec![Point { at, speed: 0.0, stay: 0.0 }, Point { at, speed: 0.0, stay: 45.0 }];
            let mut visit = visitor(&hangar, kind);
            visit.flight = Flight::new(&hangar.0[kind].spec, way);
            for _ in 0..200 {
                visit.flight.step(1.0 / 30.0);
            }
            assert!(visit.flight.rests());
            assert!(!visit.has_pilot());
        }
    }

    #[test]
    fn an_implicit_film_pilot_requires_a_working_aircraft_and_an_unassigned_seat() {
        let mut plane = Aircraft::new(2, Craft::new(Vec3::Y * 40.0, 0.5));
        let mut v = Vehicle { shape: 1.0, ..default() };
        assert_eq!(Crew::film(&plane, &v, true, true), None, "parked");
        plane.craft.engine = true;
        assert_eq!(Crew::film(&plane, &v, false, true), None, "ordinary craft");
        assert_eq!(Crew::film(&plane, &v, true, false), None, "after the shot");
        assert_eq!(Crew::film(&plane, &v, true, true), Some(Crew::Film(2)));
        v.seats[0] = Some(Entity::PLACEHOLDER);
        assert_eq!(Crew::film(&plane, &v, true, true), None, "named actor");
        v.seats[0] = None;
        v.shape = 0.0;
        assert_eq!(Crew::film(&plane, &v, true, true), None, "wreck");
    }

    #[test]
    fn both_service_helicopters_lose_the_pilot_when_grounded_or_wrecked() {
        assert_eq!(Crew::police(&Helicopter::default()), None);
        assert_eq!(Crew::police(&Helicopter { turns: true, ..default() }), Some(Crew::Police));
        assert_eq!(Crew::police(&Helicopter { turns: true, wreck: true, ..default() }), None);
        assert_eq!(Crew::army(&Gunship::default()), None);
        assert_eq!(Crew::army(&Gunship { rotor: 1.0, ..default() }), Some(Crew::Army));
        assert_eq!(Crew::army(&Gunship { rotor: 1.0, wreck: true, ..default() }), None);
    }

    fn clear_side(parts: &[Part], eye: Vec3, target: Vec3) -> bool {
        let way = target - eye;
        parts.iter().filter(|p| p.name != "glass").flat_map(|p| p.vertices.chunks_exact(3)).all(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]));
            let (ab, ac) = (b - a, c - a);
            let across = way.cross(ac);
            let det = ab.dot(across);
            if det < 1e-8 {
                return true;
            }
            let start = eye - a;
            let cross = start.cross(ab);
            let (u, v, far) = (start.dot(across) / det, way.dot(cross) / det, ac.dot(cross) / det);
            u < 0.0 || v < 0.0 || u + v > 1.0 || !(0.001..1.0).contains(&far)
        })
    }

    #[test]
    fn each_civilian_model_has_a_side_view_of_the_pilots_head() {
        let hangar = hangar();
        for (kind, model) in hangar.0.iter().enumerate() {
            let crew = Crew::Visitor(kind);
            let seat = crew.seat(&hangar);
            let (mesh, head) = crew.figure(&hangar, &seat);
            assert!((50..3000).contains(&mesh.count_vertices()), "{}", model.spec.id);
            let head = seat.transform_point(head);
            // The camera is just forward of the short side of the cockpit, like the play script.
            let side = if seat.translation.x < 0.0 { -1.0 } else { 1.0 };
            let eye = head + Vec3::new(side * 8.0, 0.18, 1.05);
            assert!(
                [-0.10, -0.05, 0.0, 0.05].into_iter().any(|up| clear_side(&model.parts, eye, head + up * Vec3::Y)),
                "{}: head at {head}, eye at {eye}",
                model.spec.id
            );
        }
    }
}
