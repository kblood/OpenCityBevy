//! What a pilot has before them in first person. The models of the aircraft have a cabin with window frames, seats and a low panel of
//! their own; here come the instruments above that panel and the upper part of the stick or the yoke, which moves, with their hands on
//! it. Like the inside of a car: built once for each model, on the player's craft only, and only while they look out of it.

use super::Fit;
use crate::{
    game::Game,
    join::shapes,
    look::TAG_TINT,
    stage::{Drawn, Stage},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_air::{
    plugin::{Aircraft, Hangar},
    shape::Moving,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Stick,
    Yoke,
    /// The bar under the wing of the ultralight, which its model has.
    Bar,
}

struct Deck {
    /// Two corners of the instruments' box, in the frame of the model.
    panel: [Vec3; 2],
    held: Held,
    /// The top of the model's own stick or yoke, from the pilot's hips: what moves grows out of it.
    foot: Vec3,
}

const fn deck(panel: [[f32; 3]; 2], held: Held, foot: [f32; 3]) -> Deck {
    Deck { panel: [Vec3::from_array(panel[0]), Vec3::from_array(panel[1])], held, foot: Vec3::from_array(foot) }
}
/// In the order of [`oc_air::spec::IDS`].
const DECKS: [Deck; 7] = [
    deck([[-0.28, 1.27, 1.185], [0.28, 1.43, 1.36]], Held::Stick, [0.0, 0.17, 0.36]),
    deck([[-0.52, 1.44, 1.905], [0.52, 1.60, 2.05]], Held::Stick, [0.0, 0.17, 0.38]),
    deck([[-0.36, 1.42, 0.815], [0.36, 1.61, 0.92]], Held::Yoke, [0.0, 0.12, 0.53]),
    deck([[-0.21, 1.36, 0.735], [0.21, 1.49, 0.88]], Held::Stick, [0.0, 0.15, 0.30]),
    deck([[-0.50, 2.10, 1.165], [0.50, 2.25, 1.30]], Held::Yoke, [0.0, 0.20, 0.53]),
    deck([[-0.70, 1.96, 4.065], [0.70, 2.11, 4.20]], Held::Yoke, [0.0, 0.22, 0.54]),
    deck([[-0.15, 1.08, 1.02], [0.15, 1.22, 1.10]], Held::Bar, [0.0; 3]),
];

/// Where the hand is on the stick and the middle of the yoke, from the hips.
const STICK: Vec3 = Vec3::new(0.0, 0.50, 0.46);
const YOKE: Vec3 = Vec3::new(0.0, 0.45, 0.47);
/// The hands on the yoke's horns, from its middle; on the bar, from the hips; and on the lever at the pilot's left.
const HORN: Vec3 = Vec3::new(0.14, 0.05, 0.0);
const BAR: Vec3 = Vec3::new(0.3, 0.46, 0.54);
const LEVER: [Vec3; 2] = [Vec3::new(0.26, -0.12, 0.06), Vec3::new(0.25, 0.49, 0.46)];
/// How far the column goes with the nose and with the wings, and how far the yoke turns, at full stick, radians.
const NOSE: f32 = 0.20;
const BANK: f32 = 0.25;
const ROLL: f32 = 0.7;

impl Deck {
    fn top(&self) -> Vec3 {
        if self.held == Held::Yoke { YOKE } else { STICK }
    }
    /// How the column leans, and how the yoke on it is turned. As in [`oc_air::flight::Controls`] `nose` goes ahead, `bank` to the left.
    fn turns(&self, m: &Moving) -> (Quat, Quat) {
        let ahead = Quat::from_rotation_x(m.nose * NOSE);
        match self.held {
            Held::Yoke => (ahead, Quat::from_rotation_z(-m.bank * ROLL)),
            _ => (Quat::from_rotation_z(-m.bank * BANK) * ahead, Quat::IDENTITY),
        }
    }
}

/// The left and the right hand of whoever flies this and looks out of it, from their hips.
pub fn hands(kind: usize, m: &Moving) -> [Vec3; 2] {
    let deck = &DECKS[kind];
    let (column, yoke) = deck.turns(m);
    let arm = deck.top() - deck.foot;
    match deck.held {
        Held::Stick => [LEVER[1], deck.foot + column * arm],
        Held::Yoke => [1.0, -1.0].map(|s| deck.foot + column * (arm + yoke * (HORN * Vec3::new(s, 1.0, 1.0)))),
        Held::Bar => [1.0, -1.0].map(|s| BAR * Vec3::new(s, 1.0, 1.0)),
    }
}

/// As [`super::dry`], in an aircraft with a cabin.
pub fn dry(game: &Game, crafts: &Query<&Aircraft>) -> Option<Vec4> {
    game.eye.own.filter(|o| o.seat.is_some())?;
    let a = crafts.get(game.at_wheel?).ok()?;
    (DECKS[a.kind].held != Held::Bar).then(|| super::round(game.eye.place))
}

/// A square rod from one place to another.
pub(super) fn rod(fit: &mut Fit, from: Vec3, to: Vec3, half: f32, hex: u32) {
    let along = to - from;
    let axes = Mat3::from_quat(Quat::from_rotation_arc(Vec3::Y, along.normalize()));
    fit.0.cuboid((from + to) / 2.0, Vec3::new(half, along.length() / 2.0, half), axes, 0x3f, Fit::paint(hex), Fit::paint(hex));
}

/// The instruments and the lever, in the frame of the model. `hips` are the pilot's.
fn panel(deck: &Deck, hips: Vec3) -> Fit {
    let mut fit = Fit(default());
    let [low, high] = deck.panel;
    fit.block(low, high, 0x2b2d32, 0x3a3c42);
    // A lid against the sun.
    fit.block(Vec3::new(low.x - 0.01, high.y, low.z - 0.04), high + Vec3::new(0.01, 0.015, 0.0), 0x1d1e22, 0x1d1e22);
    let half = (high.x - low.x) / 2.0;
    let clocks: &[f32] = if half < 0.2 { &[0.075, -0.075] } else { &[0.11, 0.0, -0.11] };
    let middle = if half < 0.2 { (low.x + high.x) / 2.0 } else { hips.x.clamp(low.x + 0.16, high.x - 0.16) };
    for x in clocks {
        fit.dial(Vec3::new(middle + x, high.y - 0.065, low.z - 0.004), 0.045);
    }
    if deck.held == Held::Stick {
        let [foot, grip] = LEVER.map(|p| hips + p);
        rod(&mut fit, foot, grip, 0.014, 0x34363c);
        rod(&mut fit, foot.lerp(grip, 0.75), foot.lerp(grip, 1.1), 0.02, 0x17181b);
    }
    fit
}

/// What moves, from its foot, and the yoke round its middle.
fn column(deck: &Deck) -> Fit {
    let mut fit = Fit(default());
    let top = deck.top() - deck.foot;
    let way = top.normalize();
    rod(&mut fit, way * -0.02, top, 0.014, 0x34363c);
    if deck.held == Held::Stick {
        rod(&mut fit, top - way * 0.06, top + way * 0.06, 0.021, 0x17181b);
    }
    fit
}
fn yoke() -> Fit {
    let mut fit = Fit(default());
    fit.block(Vec3::new(-0.045, -0.03, -0.02), Vec3::new(0.045, 0.03, 0.02), 0x24262b, 0x3c3f46);
    for s in [1.0, -1.0] {
        let mut block = |a: Vec3, b: Vec3| {
            let (a, b) = (a * Vec3::new(s, 1.0, 1.0), b * Vec3::new(s, 1.0, 1.0));
            fit.block(a.min(b), a.max(b), 0x17181b, 0x24262b);
        };
        block(Vec3::new(0.04, -0.018, -0.013), Vec3::new(0.15, 0.012, 0.013));
        block(Vec3::new(HORN.x - 0.016, -0.018, -0.015), Vec3::new(HORN.x + 0.016, 0.10, 0.015));
    }
    fit
}

/// The meshes of one model: the panel, and what moves.
type Made = (Drawn, Option<Drawn>, Option<Drawn>);

/// The craft that has them now.
pub(crate) struct Shown {
    craft: Entity,
    panel: Entity,
    column: Option<Entity>,
    yoke: Option<Entity>,
}

/// Hangs all this on the player's craft while they look out of it, moves it with the sticks, and takes it away again.
pub(crate) fn show(
    mut commands: Commands,
    (game, stage, hangar): (Res<Game>, Res<Stage>, Option<Res<Hangar>>),
    mut meshes: ResMut<Assets<Mesh>>,
    crafts: Query<&Aircraft>,
    mut moves: Query<&mut Transform, With<super::Steers>>,
    mut made: Local<HashMap<usize, Made>>,
    mut shown: Local<Option<Shown>>,
) {
    let looks_out = game.eye.own.is_some_and(|o| o.seat.is_some());
    let now = game.at_wheel.filter(|_| looks_out).and_then(|e| Some((e, crafts.get(e).ok()?)));
    if let Some(old) = shown.take_if(|s| Some(s.craft) != now.map(|n| n.0)) {
        // The yoke goes with its column.
        for piece in [Some(old.panel), old.column].into_iter().flatten() {
            commands.entity(piece).try_despawn();
        }
    }
    let (Some((craft, a)), Some(hangar)) = (now, hangar) else { return };
    let deck = &DECKS[a.kind];
    let (column_turns, yoke_turns) = deck.turns(&a.moving);
    if let Some(shown) = &*shown {
        for (piece, turn) in [(shown.column, column_turns), (shown.yoke, yoke_turns)] {
            if let Some(piece) = piece
                && let Ok(mut at) = moves.get_mut(piece)
                && at.rotation != turn
            {
                at.rotation = turn;
            }
        }
        return;
    }
    let hips = hangar.0[a.kind].spec.seats[0].at;
    let (panel_drawn, column_drawn, yoke_drawn) = made.entry(a.kind).or_insert_with(|| {
        let mut dress = |fit: Fit| -> Drawn {
            let mesh: (Mesh, Aabb) = fit.0.finish();
            shapes::dress(&stage, &mut meshes, mesh)
        };
        let moving = (deck.held != Held::Bar).then(|| dress(column(deck)));
        (dress(panel(deck, hips)), moving, (deck.held == Held::Yoke).then(|| dress(yoke())))
    });
    let mut piece = |drawn: &Drawn, at: Transform, on: Entity| {
        commands.spawn((drawn.clone(), at, MeshTag::new(TAG_TINT | 0xff_ffff), super::Steers, ChildOf(on))).id()
    };
    let panel = piece(panel_drawn, Transform::IDENTITY, craft);
    let foot = Transform::from_translation(hips + deck.foot).with_rotation(column_turns);
    let column = column_drawn.as_ref().map(|d| piece(d, foot, craft));
    let middle = Transform::from_translation(deck.top() - deck.foot).with_rotation(yoke_turns);
    let yoke = column.zip(yoke_drawn.as_ref()).map(|(on, d)| piece(d, middle, on));
    *shown = Some(Shown { craft, panel, column, yoke });
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_air::spec::IDS;
    use std::path::Path;

    /// About where the figures have the eye of somebody who sits, from their hips.
    const EYE: Vec3 = Vec3::new(0.0, 0.73, 0.05);

    fn all() -> impl Iterator<Item = (&'static str, usize, oc_air::plugin::Model)> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/aircraft");
        IDS.into_iter().enumerate().map(move |(i, id)| {
            let text = std::fs::read_to_string(folder.join(format!("{id}.json"))).unwrap();
            let model =
                oc_air::plugin::Model { spec: oc_air::spec::Spec::read(&text).unwrap(), parts: oc_air::shape::read(&text).unwrap() };
            (id, i, model)
        })
    }

    #[test]
    fn the_instruments_are_in_sight_and_inside_the_windscreen() {
        for (id, i, model) in all() {
            let (deck, eye) = (&DECKS[i], model.spec.seats[0].at + EYE);
            let [low, high] = deck.panel;
            assert!(low.cmplt(high).all(), "{id}");
            let down = |y: f32| ((eye.y - y) / (low.z - eye.z)).atan().to_degrees();
            // The picture shows 30 degrees down, and the pilot looks over the lid.
            assert!(down(high.y) > 14.0 && down(high.y - 0.065) < 34.0, "{id}: {} to {}", down(high.y), down(high.y - 0.065));
            let skin: Vec<[f32; 8]> =
                model.parts.iter().filter(|p| ["body", "glass"].contains(&p.name.as_str())).flat_map(|p| p.vertices.clone()).collect();
            for (x, z) in [(low.x, low.z), (high.x, low.z), (low.x, high.z), (high.x, high.z)] {
                let to = Vec3::new(x, high.y + 0.015, z) - eye;
                let free = super::super::free(&skin, eye, to.normalize(), 9.0);
                assert!(free > to.length() - 0.01, "{id}: the corner at {x} {z} is {} m off, the skin {free}", to.length());
            }
        }
    }

    #[test]
    fn the_hands_go_with_the_sticks() {
        for (id, i, model) in all() {
            let at = |nose: f32, bank: f32| hands(i, &Moving { nose, bank, ..default() });
            let (rest, ahead, left) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0));
            for hand in [rest, ahead, left, at(-1.0, -1.0)].into_iter().flatten() {
                let shoulder = Vec3::new(0.18 * hand.x.signum(), 0.5, 0.0);
                assert!(hand.distance(shoulder) < 0.62, "{id}: {hand} is out of reach");
                // Not in the instruments.
                assert!((model.spec.seats[0].at + hand).z < DECKS[i].panel[0].z, "{id}: {hand}");
            }
            // Both are in the picture, which ends 30 degrees under the way they look: the backs of the hands at least.
            let eye = oc_figures::figure::eye_over_the_hips(0.0);
            for to in rest.map(|hand| hand + Vec3::Y * 0.04 - eye) {
                let down = (-to.y).atan2(to.z);
                assert!(down < 30f32.to_radians() + crate::game::RESTS - 0.03 && to.x.abs() < to.z, "{id}: a hand at {to} from the eye");
            }
            match DECKS[i].held {
                Held::Stick => assert!(ahead[1].z > rest[1].z + 0.03 && left[1].x > rest[1].x + 0.03 && left[0] == rest[0], "{id}"),
                Held::Yoke => {
                    assert!(rest[0].x > 0.1 && rest[1].x < -0.1 && ahead[0].z > rest[0].z + 0.03, "{id}");
                    assert!(left[0].y < rest[0].y - 0.05 && left[1].y > rest[1].y + 0.05, "{id}: the left horn comes down");
                }
                Held::Bar => assert!(rest == ahead && rest == left, "{id}"),
            }
        }
    }

    #[test]
    fn it_is_a_little_furniture() {
        for (id, i, model) in all() {
            let deck = &DECKS[i];
            let count = panel(deck, model.spec.seats[0].at).0.triangles() + column(deck).0.triangles() + yoke().0.triangles();
            assert!((60..200).contains(&count), "{id}: {count} triangles");
        }
    }
}
