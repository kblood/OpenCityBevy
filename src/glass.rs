//! Who sits behind the glass of a car. The panes are part of its skin and wholly dark, so nobody could be seen through them, and every car
//! seemed to drive by itself. Making them glass would show that a body has no inside. So the shader gets the places of those who sit near
//! the eye, and `assets/sky/retro.wesl` leaves out dots of a pane just where it is in front of one of them: what shows through is the
//! figure that sits there anyway. 256 bytes a frame, no draw call, and only the dots of a pane count.

use crate::{
    game::Game,
    look::{Live, SEATED},
    stage::Stage,
};
use bevy::{prelude::*, transform::TransformSystems};
use oc_contract::{Cast, Filming, Person, Player, Seated, View};
use oc_figures::{
    plugin::Drawn,
    wants::{Inside, Rides, Unseen},
};
use oc_hud::wants::Settings;

/// So near one looks right into a car, in Low, Middle and High; and at this many times that the panes are dark.
const REACH: [f32; 3] = [25.0, 40.0, 40.0];
const DARK: f32 = 1.3;

pub struct GlassPlugin;
impl Plugin for GlassPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, look_in.after(TransformSystems::Propagate).run_if(resource_exists::<Stage>));
    }
}

type Sitting = (With<Person>, With<Seated>, Without<Rides>, Without<Inside>, Without<Unseen>);

fn look_in(
    (game, view, settings, filming): (Res<Game>, Res<View>, Res<Settings>, Option<Res<Filming>>),
    people: Query<(&Transform, &Drawn, Has<Cast>, Has<Player>), Sitting>,
    mut near: Local<Vec<(f32, Vec3)>>,
    mut live: ResMut<Live>,
) {
    let filming = filming.map_or_else(default, |f| *f);
    // Who looks out of a car does not see themselves in it.
    let own = game.eye.own.is_some();
    let there = people.iter().filter(|(.., cast, player)| !filming.hides(*cast) && !(own && *player));
    let there = there.map(|(on, drawn, ..)| on.transform_point(drawn.head_over_the_seat()));
    live.seated = nearest(there, view.eye, settings.quality, &mut near);
}

/// The heads of the nearest, and how clear the glass before them is. 0 ends the list.
fn nearest(there: impl Iterator<Item = Vec3>, eye: Vec3, quality: usize, near: &mut Vec<(f32, Vec3)>) -> [Vec4; SEATED] {
    let reach = REACH[quality.min(2)];
    near.clear();
    near.extend(there.map(|at| (at.distance(eye), at)).filter(|n| n.0 < reach * DARK));
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut seated = [Vec4::ZERO; SEATED];
    for (to, (away, at)) in seated.iter_mut().zip(near) {
        *to = at.extend(((reach * DARK - *away) / (reach * (DARK - 1.0))).min(1.0));
    }
    seated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        car::Model,
        doors::seat_place,
        game::{ARMY, CARS, TRANSIT, car_file},
        look::read_skin,
    };
    use std::path::Path;

    #[test]
    fn one_looks_into_the_nearest_cars_and_not_into_far_ones() {
        let row = |at: &[f32], quality| nearest(at.iter().map(|x| Vec3::X * *x), Vec3::ZERO, quality, &mut vec![]).map(|s| (s.x, s.w));
        for (quality, clear) in [(0, 25.0), (1, 40.0), (2, 40.0)] {
            let [first, second, third, end, ..] = row(&[90.0, clear * 1.2, clear, 6.0], quality);
            assert_eq!([first, second], [(6.0, 1.0), (clear, 1.0)], "in {quality}");
            assert!(third.1 > 0.2 && third.1 < 0.5 && end == (0.0, 0.0), "in {quality}: {third:?} {end:?}");
        }
        // A jam has more than the list holds.
        let jam: Vec<f32> = (1..40).rev().map(|n| n as f32 * 0.5).collect();
        let last = row(&jam, 2)[SEATED - 1];
        assert_eq!(last, (SEATED as f32 * 0.5, 1.0));
    }

    #[test]
    fn the_shader_reads_the_list_where_it_is() {
        let shader = include_str!("../assets/sky/retro.wesl");
        assert!(shader.contains(&format!("const SEATED: u32 = {SEATED}u;")));
        assert!(shader.contains(&format!("const BULBS: u32 = {}u;", crate::look::BULBS)));
    }

    /// The same as `is_glass` in the shader.
    fn is_glass(texel: &[u8]) -> bool {
        let blue = (f32::from(texel[2]) - f32::from(texel[0])) / 255.0;
        texel[3] > 229 && (blue > 0.066 && blue < 0.145 || blue > 0.24 && blue < 0.32)
    }

    /// Whether nothing but glass is between two points in the frame of the model.
    fn clear(model: &Model, skin: &[u8], from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        model.vertices.chunks_exact(3).all(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]));
            let (ab, ac) = (b - a, c - a);
            let p = way.cross(ac);
            let det = ab.dot(p);
            // What turns its back is not drawn.
            if det < 1e-9 {
                return true;
            }
            let s = from - a;
            let q = s.cross(ab);
            let (u, v, far) = (s.dot(p) / det, way.dot(q) / det, ac.dot(q) / det);
            if u < 0.0 || v < 0.0 || u + v > 1.0 || !(0.001..1.0).contains(&far) {
                return true;
            }
            let [x, y] =
                [6, 7].map(|k| t[0][k] * (1.0 - u - v) + t[1][k] * u + t[2][k] * v).map(|k| (k.rem_euclid(1.0) * 128.0) as usize % 128);
            is_glass(&skin[4 * (y * 128 + x)..][..4])
        })
    }

    /// Every kind that can drive by itself, in traffic, on a line, with a job or in a sequence: somebody sits in it, and their head and
    /// chest are behind glass or behind nothing, from the front and from both sides. Bikes have their rider on top.
    #[test]
    fn every_kind_that_drives_shows_who_drives_it() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut wrong = vec![];
        for id in CARS.iter().chain(&ARMY).chain(&TRANSIT) {
            let model = Model::read(&car_file(&assets, id, "json")).unwrap();
            // The crew of these is behind plates, with a slit to look out of.
            if model.bike.is_some() || ["army_scout", "army_tracked"].contains(id) {
                continue;
            }
            let skin = read_skin(&car_file(&assets, id, "png")).unwrap();
            let hips = seat_place(&model, 0) + Vec3::Z * (model.z[0] + model.z[1]) / 2.0;
            for (side, aside, least) in [("front", Vec3::Z * 10.0, 6), ("left", Vec3::X * 8.0, 5), ("right", Vec3::X * -8.0, 5)] {
                let eye = (hips + aside).with_y(1.7);
                let across = Vec3::Y.cross(aside).normalize();
                let points =
                    [-0.15, -0.05, 0.05, 0.15].into_iter().flat_map(|x| [0.35, 0.45, 0.55, 0.65, 0.75].map(|y| across * x + Vec3::Y * y));
                let seen = points.filter(|p| clear(&model, &skin, eye, hips + p)).count();
                if seen < least {
                    wrong.push(format!("{id}: {seen} of 20 points of the driver show from the {side}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
