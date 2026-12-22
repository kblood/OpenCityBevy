//! Out of the door and down: a free fall, then the parachute.

use super::*;
use crate::{
    GRAVITY,
    chute::{Chute, LOWEST},
};

/// On somebody who has left a plane in the air with a parachute on the back. Their `Motion` is `Guided` until they are down.
#[derive(Component, Clone, Copy, Debug)]
pub struct Jump {
    /// The real one. `Body::velocity` leaves out the fall, because others take the end of a fall for a hard landing.
    pub velocity: Vec3,
    pub chute: Option<Chute>,
    fell: f32,
}
impl Jump {
    pub(super) fn new(velocity: Vec3) -> Jump {
        Jump { velocity, chute: None, fell: 0.0 }
    }
}

/// Health lost by hitting the ground, by the height it takes to get that fast: as after any other fall in the game.
fn landing(speed: f32) -> f32 {
    ((speed * speed / (2.0 * GRAVITY) - 3.5) * 12.0).max(0.0)
}

type Falling<'w, 's> =
    Query<'w, 's, (Entity, &'static mut Body, &'static mut Motion, &'static mut Jump, Has<Player>, Has<Dead>, Has<Seated>)>;

pub(super) fn fall(
    (field, town, weather, pressed): (Res<Field>, Res<Town>, Res<Weather>, Res<Pressed>),
    mut people: Falling,
    mut commands: Commands,
    mut hurt: MessageWriter<Hurt>,
    mut effect: MessageWriter<Effect>,
    mut sound: MessageWriter<PlaySound>,
) {
    let land = land_of(&town, &weather);
    for (who, mut body, mut motion, mut jump, player, dead, seated) in &mut people {
        if seated {
            commands.entity(who).try_remove::<Jump>();
            continue;
        }
        let keys = player && pressed.focus == Focus::Game;
        let height = body.at.y - land.floor(flat(body.at), body.at.y + 1.0).height;
        let pulls = if player { keys && pressed.now(Action::Jump) } else { jump.fell > 1.2 };
        if jump.chute.is_none() && pulls && !dead && height > LOWEST {
            jump.chute = Some(Chute::new(body.yaw));
            sound.write(PlaySound { name: "hit_blunt".into(), at: Some(body.at), volume: 0.5, pitch: 0.6 });
        }
        let steer = if keys { pressed.step } else { Vec2::ZERO };
        let mut v = jump.velocity;
        let mut speed = None;
        for _ in 0..field.steps {
            let before = -v.y;
            let down = match &mut jump.chute {
                Some(chute) => chute.step(&mut body.at, &mut v, steer, &land, STEP),
                None => {
                    v += (Vec3::NEG_Y * GRAVITY - v * v.length() * 0.0035) * STEP;
                    let next = body.at + v * STEP;
                    let (free, wall) = land.solids.slide(flat(next), 0.35, next.y + 0.3, next.y + 1.7);
                    if wall.is_some() {
                        (v.x, v.z) = (v.x * 0.5, v.z * 0.5);
                    }
                    let floor = land.floor(free, body.at.y + 0.6).height;
                    body.at = Vec3::new(free.x, next.y.max(floor), free.y);
                    next.y <= floor
                }
            };
            if down {
                speed = Some(before.max(0.0));
                break;
            }
        }
        jump.velocity = v;
        jump.fell += field.steps as f32 * STEP;
        if let Some(c) = jump.chute {
            body.yaw = c.yaw;
        }
        body.velocity = flat3(v);
        let Some(speed) = speed else { continue };
        let wet = land.floor(flat(body.at), body.at.y + 0.6).water;
        effect.write(Effect { kind: if wet { Fx::Splash } else { Fx::Dust }, at: body.at, way: Vec3::Y * 2.0, size: 0.8 });
        // Water is softer, but not soft.
        let amount = landing(speed) * if wet { 0.35 } else { 1.0 };
        if amount > 0.0 {
            hurt.write(Hurt { who, by: None, amount, how: Harm::Fall, at: body.at, push: Vec3::ZERO });
        }
        body.velocity = Vec3::ZERO;
        if wet {
            body.at.y -= 1.0;
        }
        motion.set_if_neq(Motion::Free);
        commands.entity(who).try_remove::<Jump>();
    }
}
