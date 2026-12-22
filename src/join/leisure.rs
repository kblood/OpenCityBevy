//! Joins the places for fun: a running game's camera, its empty hands and its help on the screen, and the shapes of its things. The
//! places themselves are built in [`super::solids`] and [`super::shapes`], and their lamps lit in `stage`.

use super::{air, shapes::dress};
use crate::{
    core::Between,
    game::Game,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    mesh::MeshTag,
    prelude::*,
};
use oc_air::wants::Look as Wish;
use oc_combat::wants::{HandsFull, TurnView, Wields};
use oc_contract::{Phase, Player, Seated};
use oc_figures::wants as figures;
use oc_hideouts::wants::Carries;
use oc_hud::wants::{Bar, Bars, Drawing, GameCard};
use oc_leisure::{
    golf, hoops, range,
    wants::{Playing, Prop},
};
use oc_water::wants::Swimmer;
use std::{collections::HashMap, f32::consts::TAU};

pub struct LeisureJoin;
impl Plugin for LeisureJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hands.in_set(Between::Begin))
            .add_systems(Update, camera.in_set(Phase::Move).after(air::camera))
            .add_systems(Update, (turn, card).in_set(Phase::React))
            .add_systems(Update, draw.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// Our bar among the others of the HUD; the first by name is shown.
const BAR: &str = "a-leisure";

type Me = (Entity, Option<&'static Wields>, Option<&'static figures::Wields>, Has<HandsFull>, Has<Swimmer>, Has<Carries>, Has<Seated>);

/// Whoever plays has put the weapon away, and may hold one of the game's instead, which is only seen.
fn hands(mut commands: Commands, playing: Res<Playing>, player: Query<Me, With<Player>>, mut lent: Local<bool>) {
    if !playing.on && !*lent {
        return;
    }
    let Ok((me, own, shown, full, swims, carries, seated)) = player.single() else { return };
    let mut e = commands.entity(me);
    if playing.on && !seated {
        *lent = true;
        if !full {
            e.try_insert(HandsFull);
        }
        if shown.is_none_or(|w| w.0 != playing.tool) {
            e.try_insert(figures::Wields(playing.tool));
        }
    } else if std::mem::take(&mut *lent) {
        if !swims && !carries {
            e.try_remove::<HandsFull>();
        }
        e.try_insert(figures::Wields(own.map_or("", |w| w.0)));
    }
}

/// The aircraft's camera has been set just before, to nothing on the ground; so ours ends with its game.
fn camera(playing: Res<Playing>, game: Option<ResMut<Game>>) {
    if let (Some(c), Some(mut game)) = (playing.camera, game) {
        // The way it looks now is the way it shall look: nothing eases back.
        let (yaw, pitch) = (game.eye.yaw, game.eye.pitch);
        game.flight = Some(Wish { anchor: c.anchor, yaw, pitch, back: c.back, fov: c.fov, roll: 0.0 });
    }
}

fn turn(playing: Res<Playing>, mut turns: MessageWriter<TurnView>) {
    if playing.on && playing.turn != Vec2::ZERO {
        turns.write(TurnView { yaw: playing.turn.x, pitch: playing.turn.y });
    }
}

fn card(playing: Res<Playing>, mut card: ResMut<GameCard>, mut bars: ResMut<Bars>) {
    if !playing.is_changed() {
        return;
    }
    match playing.bar {
        Some((text, fill, good)) => _ = bars.0.insert(BAR, Bar { text: text.into(), fill, good }),
        None if bars.0.contains_key(BAR) => _ = bars.0.remove(BAR),
        None => {}
    }
    let picture = playing.picture.as_ref();
    card.set_if_neq(GameCard {
        title: playing.title.clone(),
        text: playing.text.clone(),
        hint: playing.hint.clone(),
        cross: playing.cross,
        picture: picture.map(|p| Drawing { width: p.width, height: p.height, count: p.count, dots: p.dots.clone() }),
    });
}

// ---- shapes -------------------------------------------------------------------------------------------------------------

fn draw(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Prop), Added<Prop>>,
    mut known: Local<HashMap<String, Drawn>>,
) {
    for (e, prop) in &new {
        let drawn = known.entry(format!("{prop:?}")).or_insert_with(|| dress(&stage, &mut meshes, shape(*prop)));
        commands.entity(e).try_insert((drawn.clone(), NoFrustumCulling, MeshTag::new(TAG_TINT | 0xff_ffff)));
    }
}

fn plain(hex: u32) -> Paint {
    Paint::new(hex, Layer::Plain)
}

/// A ball of `bands` rings, each with a colour of its own; a middle band of another colour shows how it rolls.
fn ball(out: &mut Builder, middle: Vec3, r: f32, sides: usize, colours: [u32; 5]) {
    let ring = |i: usize| {
        let a = (i as f32 / colours.len() as f32 - 0.5) * std::f32::consts::PI;
        (a.cos() * r, a.sin() * r)
    };
    for (i, hex) in colours.into_iter().enumerate() {
        let ((low, foot), (high, top)) = (ring(i), ring(i + 1));
        // The ends come to a point, but never to nothing.
        out.cone(middle + Vec3::Y * foot, low.max(0.002), high.max(0.002), top - foot, sides, 0.0, plain(hex), false);
    }
}

fn shape(prop: Prop) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    // A bar along +z, one metre long.
    let bar = |out: &mut Builder, thick: f32, from: f32, to: f32, paint: Paint| {
        out.block(Vec3::Z * (from + to) / 2.0, Vec3::new(thick, thick, to - from), paint);
    };
    match prop {
        Prop::Basketball => {
            const ORANGE: u32 = 0xd8702c;
            ball(&mut out, Vec3::ZERO, hoops::BALL, 10, [ORANGE, 0xc8622a, 0x3a2418, ORANGE, 0xc8622a]);
        }
        // Twice its size, or it would be less than a dot of the picture.
        Prop::GolfBall => ball(&mut out, Vec3::Y * golf::BALL * 0.4, golf::BALL * 1.4, 8, [0xf4f2ea; 5]),
        Prop::Target => {
            let middle = Vec3::Y * range::RINGS[2].0;
            out.block(middle - Vec3::Z * 0.02, Vec3::new(0.66, 0.62, 0.02), plain(0x5a4a38));
            let hexes = [0xe8e4d8, 0x2f6fa8, 0xc83a2c];
            for (i, hex) in hexes.into_iter().enumerate() {
                disc(&mut out, middle + Vec3::Z * (0.002 + 0.006 * i as f32), range::RINGS[2 - i].0, plain(hex));
            }
        }
        Prop::Hole => disc(&mut out, Vec3::ZERO, 0.022, plain(0x101010)),
        Prop::Sails => {
            for i in 0..4 {
                let turned = Mat3::from_rotation_z(i as f32 * TAU / 4.0);
                let mut part = |at: Vec3, half: Vec3, hex: u32| out.cuboid(turned * at, half, turned, 0x3f, plain(hex), plain(hex));
                part(Vec3::new(0.0, -0.975, 0.0), Vec3::new(0.04, 0.975, 0.03), 0x4a3a2c);
                part(Vec3::new(0.16, -1.2, 0.01), Vec3::new(0.2, 0.74, 0.012), 0xe8e4d8);
                part(Vec3::new(0.16, -1.2, 0.024), Vec3::new(0.2, 0.05, 0.006), 0xb8402f);
            }
            out.block(Vec3::Z * 0.04, Vec3::new(0.24, 0.24, 0.14), plain(0x4a3a2c));
        }
        Prop::Screen => {
            let glow = |hex: u32| plain(hex).code(LAMP);
            out.block(Vec3::ZERO, Vec3::new(0.62, 0.42, 0.02), glow(0x1c2e52));
            // The lighthouse, its beam and a ship.
            out.block(Vec3::new(0.0, -0.03, 0.012), Vec3::new(0.04, 0.12, 0.01), glow(0xe8e4d6));
            out.block(Vec3::new(0.14, 0.05, 0.012), Vec3::new(0.24, 0.05, 0.01), glow(0xffec8c));
            out.block(Vec3::new(0.24, 0.0, 0.012), Vec3::new(0.05, 0.03, 0.01), glow(0xc8543c));
        }
        Prop::Float => {
            out.cone(Vec3::Y * -0.05, 0.02, 0.05, 0.05, 6, 0.0, plain(0xf0ede4), false);
            out.cone(Vec3::ZERO, 0.05, 0.015, 0.07, 6, 0.0, plain(0xd8402c), true);
            out.cone(Vec3::Y * 0.07, 0.008, 0.008, 0.07, 4, 0.0, plain(0xf0c040), true);
        }
        Prop::Rod => {
            bar(&mut out, 0.036, -0.1, 0.16, plain(0x2a2420));
            bar(&mut out, 0.022, 0.16, 0.6, plain(0x9a6a38));
            bar(&mut out, 0.013, 0.6, 1.0, plain(0xc89a58));
            out.block(Vec3::new(0.0, -0.05, 0.1), Vec3::new(0.06, 0.07, 0.03), plain(0xa8acb0));
        }
        Prop::Line => bar(&mut out, 0.006, 0.0, 1.0, plain(0xe8ecec)),
        Prop::Club => {
            bar(&mut out, 0.03, 0.0, 0.25, plain(0x1c1c20));
            bar(&mut out, 0.016, 0.25, 1.0, plain(0xb8bcc0));
            out.block(Vec3::new(0.0, 0.0, 0.99), Vec3::new(0.13, 0.04, 0.03), plain(0x8c9298));
        }
        Prop::Guide => {
            for i in 0..5 {
                let from = 0.12 + 0.18 * i as f32;
                bar(&mut out, 0.022, from, from + 0.1, plain(0xffd860).code(LAMP));
            }
        }
    }
    out.finish()
}

/// A round of eight corners that looks along +z.
fn disc(out: &mut Builder, middle: Vec3, r: f32, paint: Paint) {
    let on = |i: usize| {
        let (s, c) = ((i as f32 + 0.5) * TAU / 8.0).sin_cos();
        middle + Vec3::new(c * r, s * r, 0.0)
    };
    for i in 0..8 {
        out.triangle([middle, on(i), on(i + 1)], [Vec2::ZERO; 3], paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_have_the_size_their_game_thinks() {
        let size = |p: Prop| {
            let (_, b) = shape(p);
            (Vec3::from(b.center), Vec3::from(b.half_extents) * 2.0)
        };
        for p in [Prop::Line, Prop::Guide, Prop::Club, Prop::Rod] {
            let (middle, long) = size(p);
            let end = middle.z + long.z / 2.0;
            assert!((0.9..=1.01).contains(&end) && middle.z - long.z / 2.0 > -0.15, "{p:?} ends at {end}");
        }
        let (middle, board) = size(Prop::Target);
        assert!((middle.y - 0.31).abs() < 0.01 && (board.y - 0.62).abs() < 0.03, "{middle} {board}");
        let (_, sails) = size(Prop::Sails);
        assert!((sails.y - 3.9).abs() < 0.05);
        assert!((size(Prop::Basketball).1.y - 2.0 * hoops::BALL).abs() < 0.01);
    }
}
