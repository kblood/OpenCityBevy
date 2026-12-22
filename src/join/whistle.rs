//! The player's whistle: crouch and reload with bare hands. One system hears the keys, makes the sound and tells everybody once;
//! dogs, horses and people each do with it what they like.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::*;
use oc_hideouts::wants::Noticed;

/// Heard this far: over a field, or from one end of a block to the other.
const REACH: f32 = 60.0;
/// Seconds until the next one.
const PAUSE: f64 = 1.2;

pub struct WhistleJoin;
impl Plugin for WhistleJoin {
    fn build(&self, app: &mut App) {
        app.add_message::<Whistled>().add_systems(Update, whistle.in_set(Between::Begin).run_if(resource_exists::<Town>));
    }
}

type OnFoot = (With<Player>, Without<Seated>, Without<Dead>);

fn whistle(
    (pressed, held, clock): (Res<Pressed>, Option<Res<Held>>, Res<Clock>),
    noticed: Option<Res<Noticed>>,
    me: Query<(Entity, &Body, &Act), OnFoot>,
    mut last: Local<Option<f64>>,
    mut whistled: MessageWriter<Whistled>,
    mut sound: MessageWriter<PlaySound>,
) {
    let keys = pressed.focus == Focus::Game && pressed.is(Action::Crouch) && pressed.now(Action::Reload);
    let bare = held.is_none_or(|h| h.weapon.is_empty());
    // Near guards it is low, and meant for them: the hideouts answer the same keys.
    if !keys || !bare || noticed.is_some_and(|n| n.near) {
        return;
    }
    let Ok((by, body, act)) = me.single() else { return };
    let again = last.is_some_and(|at| (0.0..PAUSE).contains(&(clock.seconds - at)));
    if again || matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp) {
        return;
    }
    *last = Some(clock.seconds);
    whistled.write(Whistled { by, at: body.at, reach: REACH });
    sound.write(PlaySound { name: "whistle".into(), at: Some(body.at + Vec3::Y * 1.6), volume: 1.0, pitch: 1.1 });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often it is heard, and how often others are told.
    #[derive(Resource, Default)]
    struct Heard(usize, usize);
    fn listen(mut heard: ResMut<Heard>, mut told: MessageReader<Whistled>, mut sounds: MessageReader<PlaySound>) {
        heard.0 += sounds.read().filter(|s| s.name == "whistle").count();
        heard.1 += told.read().count();
    }

    fn game() -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<Whistled>().add_message::<PlaySound>().init_resource::<Heard>().init_resource::<Noticed>();
        app.insert_resource(Pressed { down: vec![Action::Crouch, Action::Reload], just: vec![Action::Reload], ..default() });
        app.init_resource::<Held>().insert_resource(Clock { seconds: 100.0, ..default() });
        app.add_systems(Update, (whistle, listen).chain());
        let me = app.world_mut().spawn((Player, Body::default(), Act::Move)).id();
        (app, me)
    }
    fn heard(app: &mut App) -> (usize, usize) {
        app.update();
        let h = app.world().resource::<Heard>();
        (h.0, h.1)
    }

    #[test]
    fn one_whistle_is_one_sound_and_one_message() {
        let (mut app, _) = game();
        assert_eq!(heard(&mut app), (1, 1));
        assert_eq!(heard(&mut app), (1, 1), "too soon for another");
        app.world_mut().resource_mut::<Clock>().seconds += 2.0;
        assert_eq!(heard(&mut app), (2, 2));
        app.world_mut().resource_mut::<Pressed>().down.clear();
        app.world_mut().resource_mut::<Clock>().seconds += 2.0;
        assert_eq!(heard(&mut app), (2, 2), "standing up the key loads a gun");
    }

    #[test]
    fn nobody_whistles_with_a_gun_in_a_car_or_beside_guards() {
        let (mut app, _) = game();
        app.world_mut().resource_mut::<Held>().weapon = "pistol".into();
        assert_eq!(heard(&mut app), (0, 0));
        let (mut app, me) = game();
        app.world_mut().entity_mut(me).insert(Seated { car: me, seat: 0 });
        assert_eq!(heard(&mut app), (0, 0));
        let (mut app, me) = game();
        app.world_mut().entity_mut(me).insert(Act::Cuffed);
        assert_eq!(heard(&mut app), (0, 0));
        let (mut app, _) = game();
        app.world_mut().resource_mut::<Noticed>().near = true;
        assert_eq!(heard(&mut app), (0, 0));
    }
}
