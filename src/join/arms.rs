//! The arsenal in the joined game: what is thrown is drawn and heard, its blast is the vehicles' blast, the way of a throw is shown,
//! and the glass, the wheel and the parts for guns go to the camera, the HUD and the shops.

use super::shapes::{dress, ring_mesh};
use crate::{core::Between, game::Game, look::*, stage::Stage};
use bevy::{camera::visibility::NoFrustumCulling, mesh::MeshTag, prelude::*};
use oc_combat::{
    throw::DOTS,
    wants::{self as combat, WheelView},
    wheel::NAMES,
};
use oc_contract::{Phase, Town};
use oc_economy::{goods, wants as economy};
use oc_figures::wants as figures;
use oc_hud::{view::WheelShown, wants as hud};
use oc_sound::wants::Hum;
use oc_vehicles::wants as vehicles;

/// The dots on the way of a throw, and the ring where it comes down.
const WAY: u32 = 0xff_f0b8;
const END: u32 = 0xff_9a3c;

pub struct ArmsJoin;
impl Plugin for ArmsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (blasts, flying, burning, parts).in_set(Between::Begin))
            .add_systems(Update, (glass, wheel).in_set(Between::Begin))
            .add_systems(Update, way.in_set(Phase::Show).run_if(resource_exists::<Stage>.and_then(resource_exists::<Town>)));
    }
}

/// What goes off is a blast like that of a car: it hurts, breaks, frightens and is heard the same way.
fn blasts(mut asked: MessageReader<combat::Blast>, mut out: MessageWriter<vehicles::Blast>) {
    out.write_batch(asked.read().map(|b| vehicles::Blast { at: b.at, by: b.by, size: b.size }));
}

fn flying(mut commands: Commands, thrown: Query<(Entity, &combat::Flies), Changed<combat::Flies>>) {
    for (e, thing) in &thrown {
        commands.entity(e).try_insert((figures::Loose(thing.0.shape().into()), figures::Airborne));
    }
}

fn burning(mut commands: Commands, fires: Query<Entity, Added<combat::Burns>>) {
    for e in &fires {
        commands.entity(e).try_insert(Hum { sound: "fire", volume: 0.9, pitch: 1.0 });
    }
}

/// The gun shop sells a part only for a gun that takes it, and nothing thrown to somebody whose pockets are full of it.
fn parts(fits: Res<combat::Fits>, mut shop: ResMut<economy::GunParts>) {
    if fits.is_changed() {
        shop.0 = goods::Fits { silencer: fits.silencer, magazine: fits.magazine, full: fits.full };
    }
}

fn glass(scope: Res<combat::Scope>, mut game: ResMut<Game>, mut drawn: ResMut<hud::Scope>) {
    if scope.is_changed() {
        game.eye.scope = scope.0;
        drawn.set_if_neq(hud::Scope(scope.0.is_some()));
    }
}

fn wheel(now: Res<combat::WheelNow>, mut shown: ResMut<hud::Wheel>) {
    if now.is_changed() {
        shown.set_if_neq(hud::Wheel(now.0.as_ref().map(label)));
    }
}

/// The wheel in words.
fn label(w: &WheelView) -> WheelShown {
    let mut fields = [("", false); NAMES.len()];
    for (i, f) in fields.iter_mut().enumerate() {
        // Bare hands are always there.
        *f = (w.fields[i].map_or(NAMES[i], |v| v.name), i == 0 || w.fields[i].is_some());
    }
    let Some(at) = w.fields.get(w.at).copied().flatten() else {
        let name = NAMES.get(w.at).copied().unwrap_or_default();
        let count = if w.at == 0 { "Nothing in hand" } else { "None" };
        return WheelShown { at: w.at, fields, name: name.into(), count: count.into(), hint: String::new() };
    };
    let mut count = match at {
        v if v.thrown => format!("x{}", v.loaded),
        // A club has no rounds.
        v if v.loaded + v.spare == 0 && w.at == 1 => String::new(),
        v => format!("{} / {}", v.loaded, v.spare),
    };
    if at.silenced {
        count += ", silenced";
    }
    let hint = if at.of > 1 { format!("{{last-weapon}}: another, {} here", at.of) } else { String::new() };
    WheelShown { at: w.at, fields, name: at.name.into(), count, hint }
}

/// The way of a throw while the arm is back: a fixed row of dots and a ring, made with the first throw and hidden in between.
fn way(
    mut commands: Commands,
    stage: Res<Stage>,
    aimed: Res<combat::Aimed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut pool: Local<Vec<Entity>>,
    mut drawn: Query<(&mut Transform, &mut Visibility)>,
) {
    if pool.is_empty() {
        if aimed.0.is_none() {
            return;
        }
        let mut out = Builder::default();
        out.block(Vec3::ZERO, Vec3::splat(0.07), Paint::new(0xffffff, Layer::Plain));
        let dot = dress(&stage, &mut meshes, out.finish());
        let ring = dress(&stage, &mut meshes, ring_mesh());
        for i in 0..=DOTS {
            let (part, colour) = if i < DOTS { (dot.clone(), WAY) } else { (ring.clone(), END) };
            let parts = (part, NoFrustumCulling, MeshTag::new(TAG_TINT | colour), Transform::IDENTITY, Visibility::Hidden);
            pool.push(commands.spawn(parts).id());
        }
        return;
    }
    // Not `is_changed`: the pool came a frame after the first way.
    for (i, e) in pool.iter().enumerate() {
        let Ok((mut at, mut visible)) = drawn.get_mut(*e) else { continue };
        let place = aimed.0.as_ref().and_then(|a| if i < DOTS { a.dots.get(i).copied().filter(|_| i < a.count) } else { a.end });
        let Some(place) = place else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let size = if i < DOTS { Vec3::ONE } else { Vec3::new(0.4, 0.25, 0.4) };
        at.set_if_neq(Transform::from_translation(place).with_scale(size));
        visible.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_combat::wants::FieldView;

    #[test]
    fn the_wheel_says_what_is_in_it() {
        let gun = FieldView { id: "smg", name: "Wasp", loaded: 30, spare: 90, thrown: false, silenced: true, of: 2 };
        let mut fields = [None; NAMES.len()];
        fields[3] = Some(gun);
        fields[7] = Some(FieldView { id: "grenade", name: "Pip", loaded: 4, spare: 0, thrown: true, silenced: false, of: 1 });
        let say = |at: usize| label(&WheelView { at, fields });
        assert_eq!((say(3).name.as_str(), say(3).count.as_str()), ("Wasp", "30 / 90, silenced"));
        assert!(say(3).hint.contains("{last-weapon}") && say(7).hint.is_empty());
        assert_eq!((say(7).count.as_str(), say(0).fields[0].1, say(4).fields[4].1), ("x4", true, false));
    }
}
