//! What somebody steers a boat or rides a bike with, as they see it themselves. The real thing lies so low that whoever looks ahead
//! sees neither it nor their hands, as in the cars of `WHEELED`. From within it is not drawn, but a raised one is, with both hands on
//! it and a stem down to where the real one is. Seen from outside nothing changes.

use super::{Fit, Steers, deck, deck::rod, dials, dials::Dial, two, wheel_mesh};
use crate::{
    core::{Built, Fleet},
    game::{BICYCLES, Game},
    join::shapes,
    look::TAG_TINT,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_air::plugin::Aircraft;
use oc_cockpit::{BAR_DIALS, BAR_DIPS, Face, HELM_DIALS, Parts, Rim, Style, bar, post, stick};
use oc_contract::{Body, Seated};
use oc_figures::{
    figure::{RIM, WHEEL, WHEEL_LEANS, Wheel, eye_over_the_hips},
    wants::{OwnEyes, Rides},
};
use oc_vehicles::{bike::Bike, facts};
use oc_water::{
    boat::Model as BoatModel,
    plugin::{Craft, Yard},
    wants::OwnHelm,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Held {
    Wheel,
    Bar,
    /// One stick for both hands.
    Stick,
    /// It comes from the right of whoever sits beside it.
    Tiller,
}

/// The middle of the others from the eye, like [`WHEEL`], and how far the hands are from it.
const BAR: Vec3 = Vec3::new(0.0, -0.23, 0.42);
const GRIP: f32 = 0.25;
const STICK: Vec3 = Vec3::new(0.0, -0.20, 0.44);
const TILLER: Vec3 = Vec3::new(0.0, -0.23, 0.42);
/// How far they go at full helm: the wheel and the bar round, the stick over, radians; the tiller away, metres.
const WHEEL_TURNS: f32 = 0.9;
const BAR_TURNS: f32 = 0.18;
const STICK_LEANS: f32 = 0.15;
const TILLER_GOES: f32 = 0.05;
/// Of two hands on one stick each is this far from the middle between them.
const APART: f32 = 0.052;

impl Held {
    /// What the skipper of a boat holds. The rower has two oars, which go round and stay where they are.
    fn aboard(boat: &BoatModel) -> Option<Held> {
        Some(match boat.id.as_str() {
            "skerry_speedboat" | "harbour_rib" | "harbour_patrol" | "cormorant_trawler" | "heron_cruiser" => Held::Wheel,
            "gannet_jetski" => Held::Bar,
            "reed_airboat" => Held::Stick,
            "tern_sloop" => Held::Tiller,
            _ => return None,
        })
    }

    /// Where it is and how it is turned, the left and the right hand on it, and the way of what each is closed round, to the thumb. All
    /// from the hips of somebody who leans ahead so far. `helm` is 1 for fully to the left.
    fn raised(self, lean: f32, helm: f32) -> (Transform, [Vec3; 2], [Vec3; 2]) {
        let eye = eye_over_the_hips(lean);
        // Whoever lies over the tank has the shoulders far behind the eye.
        let near = 1.0 - 0.25 * (lean - 0.2).max(0.0);
        let helm = helm.clamp(-1.0, 1.0);
        let on = |at: Transform, hand: Vec3| [1.0, -1.0].map(|side| at.transform_point(hand * side));
        // To the other hand, or up.
        let across = |at: &Transform| [at.rotation * Vec3::NEG_X, at.rotation * Vec3::X];
        match self {
            Held::Wheel => {
                let wheel = Wheel { middle: eye + WHEEL * near, rim: RIM, leans: WHEEL_LEANS, hold: 1.15 };
                let turn = Quat::from_rotation_x(WHEEL_LEANS) * Quat::from_rotation_z(-helm * WHEEL_TURNS);
                let goes = Wheel::follows(helm * WHEEL_TURNS);
                (Transform::from_translation(wheel.middle).with_rotation(turn), wheel.hands(goes), wheel.along(goes))
            }
            Held::Bar => {
                let turn = Quat::from_axis_angle(Vec3::new(0.0, 0.906, -0.423).normalize(), helm * BAR_TURNS);
                let at = Transform::from_translation(eye + BAR * near).with_rotation(turn);
                (at, on(at, Vec3::X * GRIP), across(&at))
            }
            Held::Stick => {
                let turn = Quat::from_rotation_x(helm * STICK_LEANS);
                let foot = eye + STICK - Vec3::Y * 0.3;
                let at = Transform::from_translation(foot + turn * Vec3::Y * 0.3).with_rotation(turn);
                (at, on(at, Vec3::Y * APART), [turn * Vec3::Y; 2])
            }
            Held::Tiller => {
                let at = Transform::from_translation(eye + TILLER + Vec3::Z * helm * TILLER_GOES);
                (at, on(at, Vec3::X * 0.13), across(&at))
            }
        }
    }

    /// Round its own middle. With an engine a bar has dials.
    fn fit(self, speed: Option<Face>) -> Fit {
        let mut fit = Fit(default());
        match self {
            // That of a car, which has a mesh of its own.
            Held::Wheel => {}
            Held::Bar => {
                fit.add(&bar(speed.is_some()));
                fit.add(&self.dials(speed).0);
            }
            Held::Stick => {
                rod(&mut fit, Vec3::Y * -0.3, Vec3::Y * -0.1, 0.010, 0x9a9ea8);
                fit.add(&stick(0.1));
            }
            Held::Tiller => rod(&mut fit, Vec3::X * -1.5, Vec3::X * 0.22, 0.014, 0x8a5f38),
        }
        fit
    }

    /// Two dials in a box: on the bar, and from the middle of the wheel for those who stand at one.
    fn dials(self, speed: Option<Face>) -> (Parts, Vec<Dial>) {
        match (self, speed) {
            (Held::Bar, Some(speed)) => two(BAR_DIALS.0, BAR_DIALS.1, BAR_DIALS.2, speed, Style::Work),
            (Held::Wheel, Some(speed)) => {
                let (mut parts, dials) = two(HELM_DIALS.0, HELM_DIALS.1, HELM_DIALS.2, speed, Style::Work);
                parts.add(&post(), Quat::IDENTITY, Vec3::ZERO);
                (parts, dials)
            }
            _ => default(),
        }
    }

    /// Where its stem begins, from its middle.
    fn end(self) -> Option<Vec3> {
        match self {
            Held::Wheel => Some(Vec3::ZERO),
            Held::Bar => Some(BAR_DIPS),
            Held::Stick => Some(Vec3::Y * -0.29),
            Held::Tiller => None,
        }
    }
}

/// The corners of a bike's own bars have texture coordinates from here on, as in [`super::APART`]. `top` is how high the fork ends.
pub(crate) fn mark_bars(front: &mut [[f32; 8]], top: f32) {
    let corners: Vec<Vec3> = front.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect();
    let of = |face: usize| &corners[face * 3..face * 3 + 3];
    let touch = |a: usize, b: usize| of(a).iter().any(|p| of(b).iter().any(|q| p.distance_squared(*q) < 1e-8));
    let mut left: Vec<usize> = (0..front.len() / 3).collect();
    while let Some(first) = left.pop() {
        // All that hangs together: a half of the bar, a mirror, a lever, the bell.
        let mut piece = vec![first];
        let mut next = 0;
        while let Some(&here) = piece.get(next) {
            left.retain(|face| {
                let apart = !touch(here, *face);
                if !apart {
                    piece.push(*face);
                }
                apart
            });
            next += 1;
        }
        // The fork, the lamp and the clocks are narrower, the basket is lower.
        let wide = piece.iter().flat_map(|f| of(*f)).fold(0.0, |wide: f32, p| wide.max(p.x.abs()));
        let low = piece.iter().flat_map(|f| of(*f)).fold(f32::MAX, |low, p| low.min(p.y));
        if wide > 0.141 && low > top - 0.15 {
            for face in piece {
                front[face * 3..face * 3 + 3].iter_mut().for_each(|v| v[6] += 2.0);
            }
        }
    }
}

/// What the player holds now while they look out of their own eyes: written by [`hold`], drawn by [`show`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Grasp(Option<Raised>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Raised {
    craft: Entity,
    held: Held,
    /// The scale of its speedometer, if there is an engine.
    speed: Option<Face>,
    /// In the world, how it stands when it is not turned, and where the real one's stem comes out.
    at: Transform,
    upright: Quat,
    foot: Vec3,
}

/// Puts the player's hands on the raised wheel or bar, after everybody who says where hands are and before the figures.
pub(crate) fn hold(
    (game, fleet, yard): (Res<Game>, Res<Fleet>, Option<Res<Yard>>),
    boats: Query<(&Craft, &Body)>,
    bikes: Query<(&Built, &Bike)>,
    crafts: Query<&Aircraft>,
    mut people: Query<(&Seated, &mut Rides)>,
    mut grasp: ResMut<Grasp>,
    hidden: Option<ResMut<OwnHelm>>,
    eyes: Option<ResMut<OwnEyes>>,
) {
    let (mut boat, mut rods) = (None, None);
    let looks_out = game.eye.own.is_some_and(|o| o.seat.is_some());
    let me = people.get_mut(game.me).ok().filter(|(seated, _)| looks_out && seated.seat == 0);
    let now = me.and_then(|(seated, mut rides)| {
        let craft = seated.car;
        if let Ok(a) = crafts.get(craft) {
            // Those are where they are for everybody.
            rods = Some(deck::along(a.kind, &a.moving).map(|way| rides.turn * way));
            return None;
        }
        let (held, helm, foot, speed) = if let Ok((c, body)) = boats.get(craft) {
            let model = &yard.as_ref()?.0[c.kind].model;
            let held = Held::aboard(model)?;
            boat = Some(craft);
            let mut drawn = c.boat;
            (drawn.at, drawn.yaw) = (body.at, body.yaw);
            let engine = matches!(held, Held::Wheel | Held::Bar);
            (held, drawn.helm, drawn.place(model.hub().unwrap_or_default()), engine.then(|| Face::speed(model.top_speed)))
        } else {
            let (built, bike) = bikes.get(craft).ok()?;
            let parts = fleet.models[built.model].bike.as_ref()?;
            let id = &fleet.models[built.model].id;
            let engine = !BICYCLES.contains(&id.as_str());
            let foot = rides.seat + rides.turn * (parts.through - parts.spec.seat);
            (Held::Bar, bike.steer / BAR_TURNS, foot, engine.then(|| Face::speed(facts::of(id).top_speed)))
        };
        let root = rides.root();
        let (at, hands, along) = held.raised(rides.torso_lean, helm);
        rides.hands = hands.map(|h| root.transform_point3(h));
        rods = Some(along.map(|way| root.transform_vector3(way)));
        let root = Transform::from_matrix(root.into());
        Some(Raised { craft, held, speed, at: root * at, upright: root.rotation, foot })
    });
    if let Some(mut eyes) = eyes.filter(|e| e.rods != rods) {
        eyes.rods = rods;
    }
    grasp.set_if_neq(Grasp(now));
    if let Some(mut hidden) = hidden {
        hidden.set_if_neq(OwnHelm(boat));
    }
}

/// The craft it was made for, the thing itself, and what else there is: its stem, and the dials of those who stand at a wheel.
pub(crate) struct Shown(Entity, Entity, [Option<Entity>; 2]);

/// One mesh for each of these.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Piece {
    Held(Held, Option<Face>),
    Stem,
    Dials(Face),
}

/// Draws it, and takes it away again.
pub(crate) fn show(
    mut commands: Commands,
    (grasp, stage): (Res<Grasp>, Res<Stage>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut places: Query<&mut Transform, With<Steers>>,
    (mut made, mut needle): (Local<HashMap<Piece, Drawn>>, Local<Option<Drawn>>),
    mut shown: Local<Option<Shown>>,
) {
    if let Some(Shown(_, thing, more)) = shown.take_if(|s| Some(s.0) != grasp.0.map(|g| g.craft)) {
        for piece in more.into_iter().chain([Some(thing)]).flatten() {
            commands.entity(piece).try_despawn();
        }
    }
    let Some(Raised { craft, held, speed, at, upright, foot }) = grasp.0 else { return };
    // A rod of one metre, as long as it has to be.
    let stem = held.end().map(|end| {
        let from = at.transform_point(end);
        let way = foot - from;
        let turn = Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y));
        Transform::from_translation((from + foot) / 2.0).with_rotation(turn).with_scale(Vec3::new(1.0, way.length().max(0.01), 1.0))
    });
    // The dials of a wheel stay where they are while it turns.
    let still = speed.filter(|_| held == Held::Wheel).map(|speed| (speed, at.with_rotation(upright)));
    if let Some(Shown(_, thing, [old, dials])) = &*shown {
        for (piece, to) in [(Some(*thing), Some(at)), (*old, stem), (*dials, still.map(|s| s.1))] {
            if let (Some(piece), Some(to)) = (piece, to)
                && let Ok(mut place) = places.get_mut(piece)
            {
                place.set_if_neq(to);
            }
        }
        return;
    }
    let mut piece = |what: Piece, at: Transform| {
        let drawn = made.entry(what).or_insert_with(|| {
            let mesh = match what {
                Piece::Held(Held::Wheel, _) => wheel_mesh(Rim::Helm),
                Piece::Held(held, speed) => held.fit(speed).0.finish(),
                Piece::Stem => {
                    let mut fit = Fit(default());
                    rod(&mut fit, Vec3::Y * -0.5, Vec3::Y * 0.5, 0.02, 0x3a3c43);
                    fit.0.finish()
                }
                Piece::Dials(speed) => {
                    let mut fit = Fit(default());
                    fit.add(&Held::Wheel.dials(Some(speed)).0);
                    fit.0.finish()
                }
            };
            shapes::dress(&stage, &mut meshes, mesh)
        });
        commands.spawn((drawn.clone(), at, MeshTag::new(TAG_TINT | 0xff_ffff), Steers)).id()
    };
    let thing = piece(Piece::Held(held, speed.filter(|_| held == Held::Bar)), at);
    let stem = stem.map(|at| piece(Piece::Stem, at));
    let apart = still.map(|(speed, at)| piece(Piece::Dials(speed), at));
    dials::add(&mut commands, (&stage, &mut *meshes), &mut needle, apart.unwrap_or(thing), &held.dials(speed).1);
    *shown = Some(Shown(craft, thing, [stem, apart]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cab::tests::{palm, settles, words_on_dials},
        car::Model,
        game::{BICYCLES, BIKES, RESTS, car_file},
        join::water::holds,
        ride,
    };
    use oc_figures::{
        figure::{Figure, Own, Perch},
        looks::{Kind, Looks},
    };
    use oc_water::boat::Boat;
    use std::path::{Path, PathBuf};

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
    }
    fn bikes() -> impl Iterator<Item = Model> {
        BIKES.iter().chain(&BICYCLES).map(|id| ride::read(&car_file(&assets(), id, "json")).unwrap())
    }
    fn at_rest(bike: &Model) -> Rides {
        ride::rides(&Bike::new(Vec3::ZERO, 0.0), bike.bike.as_ref().unwrap().spec, 0, 0.0)
    }

    /// Whoever holds something in first person, but in a car: `cab::tests` has those.
    fn all() -> Vec<(String, Held, Rides)> {
        let yard = Yard::read(&assets().join("boats"));
        assert_eq!(yard.0.len(), oc_water::berths::BOATS.len());
        let boats = yard.0.iter().filter_map(|kind| {
            let held = Held::aboard(&kind.model);
            // The oars of a rowing boat go round where they are.
            assert_eq!(held.is_none(), kind.model.id == "otter_rowboat", "{}", kind.model.id);
            Some((kind.model.id.clone(), held?, holds(&Boat::default().rider(&kind.model, 0, true))))
        });
        boats.chain(bikes().map(|bike| (bike.id.clone(), Held::Bar, at_rest(&bike)))).collect()
    }

    /// The palms from the eye, as the player's figure is drawn on this seat, and the eye from the hips.
    fn seen(rides: &Rides) -> ([Vec3; 2], Vec3) {
        let mut figure = Figure::new(Looks::new(Kind::Player, 0), 0.0);
        settles(&mut figure, rides.sat(), rides.seat, None);
        let up = figure.eye_from_the_seat();
        // As core places the camera.
        let own = Own { eye: rides.root().transform_point3(up), look: rides.turn, room: 2.0, wheel: None };
        settles(&mut figure, rides.sat(), rides.seat, Some(own));
        let back = rides.turn.inverse();
        ([0, 1].map(|i| back * (palm(&figure, i) - figure.eye())), up)
    }

    /// The picture is 60 degrees high and 16:9, and one looks a little down in it.
    fn in_the_picture(p: Vec3) -> bool {
        let p = Quat::from_rotation_x(-RESTS) * p;
        let half = 30f32.to_radians().tan();
        p.z > 0.1 && p.y.abs() < p.z * half && p.x.abs() < p.z * half * 16.0 / 9.0
    }

    #[test]
    fn both_hands_and_one_wheel_or_bar_are_in_the_picture_of_every_vehicle() {
        let mut misses = Vec::new();
        for (id, held, mut rides) in all() {
            let root = rides.root();
            for helm in [0.0, 1.0, -1.0] {
                let (at, hands, _) = held.raised(rides.torso_lean, helm);
                rides.hands = hands.map(|h| root.transform_point3(h));
                let (palms, up) = seen(&rides);
                for (i, palm) in palms.into_iter().enumerate() {
                    let off = (palm - (hands[i] - up)).length();
                    if off > 0.06 {
                        misses.push(format!("{id}, helm {helm}: hand {i} is {off:.3} m from what it holds"));
                    }
                    // The back of the hand. Turned as far as it goes a hand may be under the wheel.
                    if !in_the_picture(palm + Vec3::Y * 0.04) && (helm == 0.0 || held != Held::Wheel) {
                        misses.push(format!("{id}, helm {helm}: hand {i} at {palm} is not in the picture"));
                    }
                }
                // What is between the hands, or the upper half of the wheel.
                let middle = at.translation + if held == Held::Wheel { Vec3::Y * RIM } else { Vec3::ZERO };
                if !in_the_picture(middle - up) {
                    misses.push(format!("{id}, helm {helm}: {held:?} at {} is not in the picture", middle - up));
                }
            }
        }
        assert!(misses.is_empty(), "{} misses:\n{}", misses.len(), misses.join("\n"));
    }

    /// The nominal eye is that of the figure, however far somebody leans ahead.
    #[test]
    fn the_eye_over_the_hips_is_that_of_the_figure() {
        for lean in [-0.16, 0.0, 0.22, 0.62, 0.76] {
            for pose in [Perch::Sit, Perch::Astride, Perch::Stand] {
                let feet = [0.14, -0.14].map(|x| Vec3::new(x, -0.93, 0.0));
                let hands = Held::Bar.raised(lean, 0.0).1;
                let rides = Rides { pose, seat: Vec3::ZERO, turn: Quat::IDENTITY, hands, feet, torso_lean: lean };
                let (_, up) = seen(&rides);
                let off = up.distance(eye_over_the_hips(lean));
                assert!(off < 0.03, "{pose:?}, lean {lean}: {off} m");
            }
        }
    }

    /// Of the real one all is marked, so that there is only one to see, and of the rest nothing.
    #[test]
    fn the_real_one_is_told_apart() {
        let marked = |v: &[f32; 8]| v[6] > super::super::APART;
        for bike in bikes() {
            let parts = bike.bike.as_ref().unwrap();
            assert!(!bike.vertices.iter().any(marked), "{}", bike.id);
            for v in &parts.front {
                let [x, y, _, _, _, _, u, _] = *v;
                assert!((0.0..=1.0).contains(&u) || (2.0..=3.0).contains(&u), "{}: {u}", bike.id);
                // Nothing narrow, and all that reaches as far as a hand.
                assert!(!marked(v) || y > parts.through.y - 0.15, "{}: {v:?}", bike.id);
                assert!(marked(v) || x.abs() < 0.19, "{}: {v:?} is left of the bars", bike.id);
            }
            let bars = parts.front.iter().filter(|v| marked(v)).count() / 3;
            assert!(bars > 80 && bars < parts.front.len() / 3 - 60, "{}: {bars} triangles", bike.id);
        }
        let yard = Yard::read(&assets().join("boats"));
        for kind in yard.0.iter() {
            let m = &kind.model;
            let own: Vec<Vec3> =
                m.parts.iter().flat_map(|p| &p.vertices).filter(|v| marked(v)).map(|v| Vec3::new(v[0], v[1], v[2])).collect();
            let Some(held) = Held::aboard(m) else {
                assert!(own.is_empty(), "{}", m.id);
                continue;
            };
            assert!((20..=110).contains(&(own.len() / 3)), "{}: {} triangles", m.id, own.len() / 3);
            assert_eq!(m.hub().is_none(), held == Held::Tiller, "{}", m.id);
            if let Some(hub) = m.hub() {
                assert!(own.iter().all(|p| p.distance(hub) < 0.75), "{}", m.id);
            }
        }
        let (city, water) = (include_str!("../../assets/sky/retro.wesl"), include_str!("../../assets/water/water.wesl"));
        assert!(city.contains(&format!("const OWN_WHEEL: f32 = {:?};", super::super::APART)));
        assert!(water.contains(&format!("const OWN_HELM: f32 = {:?};", oc_water::boat::APART)) && water.contains("in.uv.x > OWN_HELM"));
    }

    /// With an engine there are dials, under the way ahead and over the lines that are spoken; without one there are none.
    #[test]
    fn the_dials_are_between_the_road_and_the_lines() {
        // Of the 360 rows of the picture two lines take those from here on, see `Places` in oc-hud.
        const LINES: f32 = 333.0;
        let speed = Face::speed(40.0);
        let row = |p: Vec3| {
            let p = Quat::from_rotation_x(-RESTS) * p;
            180.0 * (1.0 - p.y / p.z / 30f32.to_radians().tan())
        };
        let mut misses = Vec::new();
        for (id, held, rides) in all() {
            assert!(held.dials(None).1.is_empty(), "{id}");
            if !matches!(held, Held::Wheel | Held::Bar) || BICYCLES.contains(&id.as_str()) {
                continue;
            }
            let (_, dials) = held.dials(Some(speed));
            assert_eq!(dials.iter().map(|d| d.face).collect::<Vec<_>>(), [speed, Face::Fuel]);
            let middle = held.raised(rides.torso_lean, 0.0).0.translation - seen(&rides).1;
            for d in dials {
                let p = middle + d.at;
                let (top, end) = (p + Vec3::Y * d.r, p - Vec3::Y * d.r);
                if -top.y < top.z * 20f32.to_radians().tan() || row(end) > LINES {
                    misses.push(format!("{id}: {:?} from row {} to {}", d.face, row(top), row(end)));
                }
            }
        }
        assert!(misses.is_empty(), "{} misses:\n{}", misses.len(), misses.join("\n"));
    }

    #[test]
    fn no_words_lie_on_the_dials_of_a_boat_or_a_bike() {
        let (mut misses, mut boats) = (Vec::new(), 0);
        for (id, held, rides) in all() {
            let middle = held.raised(rides.torso_lean, 0.0).0.translation - seen(&rides).1;
            let dials: Vec<(Vec3, f32)> = held.dials(Some(Face::speed(40.0))).1.iter().map(|d| (middle + d.at, d.r)).collect();
            boats += (held == Held::Wheel && dials.len() == 2) as usize;
            misses.extend(words_on_dials(&id, &dials, false));
        }
        assert_eq!(boats, 5);
        assert!(misses.is_empty(), "{} misses:\n{}", misses.len(), misses[..misses.len().min(40)].join("\n"));
    }

    /// The hands are closed round what is there: the ways of both are along it, with the thumbs to the middle or up.
    #[test]
    fn the_thumbs_are_where_they_belong() {
        for helm in [0.0, 1.0, -1.0] {
            for held in [Held::Bar, Held::Tiller] {
                let (_, [left, right], [l, r]) = held.raised(0.2, helm);
                assert!(l.dot((right - left).normalize()) > 0.99 && r.dot((left - right).normalize()) > 0.99, "{held:?}");
            }
            let (_, _, up) = Held::Stick.raised(0.2, helm);
            assert!(up.iter().all(|u| u.y > 0.95));
            let (at, hands, along) = Held::Wheel.raised(0.0, helm);
            for (hand, way) in hands.into_iter().zip(along) {
                assert!(way.y > 0.2 && way.dot((hand - at.translation).normalize()).abs() < 0.01, "helm {helm}: {way}");
            }
        }
    }

    #[test]
    fn it_turns_the_way_the_craft_turns() {
        for held in [Held::Wheel, Held::Bar] {
            let [left, right] = [1.0, -1.0].map(|helm| held.raised(0.0, helm).1);
            // To the left the left hand comes down on a wheel, and back on a bar.
            let (sinks, comes) = (right[0].y - left[0].y, right[0].z - left[0].z);
            assert!(if held == Held::Wheel { sinks > 0.1 } else { comes > 0.05 }, "{held:?}: {left:?} {right:?}");
        }
        for held in [Held::Bar, Held::Stick, Held::Tiller] {
            assert!((10..300).contains(&held.fit(None).0.triangles()), "{held:?}");
        }
    }
}
