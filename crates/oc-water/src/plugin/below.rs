//! What happens to the player below: short of breath, which one sees and hears without the bar, and the animals that bite.

use super::*;
use crate::beasts::{Beast, Kind};

/// One of the diver's own bubbles.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bubble {
    from: Vec3,
    born: f64,
    pub size: f32,
}
impl Bubble {
    pub fn at(&self, now: f64) -> Vec3 {
        let age = (now - self.born) as f32;
        let wave = 5.0 * age + 200.0 * self.size;
        self.from + Vec3::new(0.05 * wave.sin(), 1.1 * age, 0.05 * wave.cos())
    }
}

/// The player's breath as others see it.
#[derive(Resource, Default)]
pub(super) struct Air {
    pub bubbles: Vec<Bubble>,
    /// Parts of a bubble, and how many there have been.
    owed: f32,
    made: i32,
    /// Seconds to the next heartbeat.
    beat: f32,
}

/// Bubbles a second: a few from held breath, a stream with every breath from the tank, and more and more when the air runs out.
fn lost(now: f64, tank: bool, want: f32) -> f32 {
    let calm = match tank {
        true if now % 4.2 < 1.3 => 9.0,
        true => 0.0,
        false => 0.7,
    };
    calm + 11.0 * want * want
}

pub(super) fn breathe((clock, dive): (Res<Clock>, Res<Dive>), me: Me, mut air: ResMut<Air>, mut sound: MessageWriter<PlaySound>) {
    let now = clock.seconds;
    let air = &mut *air;
    air.bubbles.retain(|b| {
        let at = b.at(now);
        (0.0..12.0).contains(&(now - b.born)) && still(flat(at)).is_some_and(|level| at.y < level - 0.05)
    });
    let Some((body, s)) = me.single().ok().and_then(|m| Some((m.1, m.3?))).filter(|(_, s)| s.way == Way::Under) else {
        (air.owed, air.beat) = (0.0, 0.0);
        return;
    };
    let want = s.want();
    air.owed += lost(now, dive.worn().tank, want) * clock.dt;
    // The head leads, or is over the chest and a little ahead.
    let ahead = Vec3::new(body.yaw.sin(), 0.8, body.yaw.cos());
    let along = if s.velocity.length() > 0.4 { s.velocity } else { ahead };
    let mouth = body.at + Vec3::Y * 1.2 + along.normalize_or(Vec3::Y) * 0.45;
    while air.owed >= 1.0 {
        air.owed -= 1.0;
        air.made = air.made.wrapping_add(1);
        let any = |k: u32| deep::any(IVec2::new(air.made, 0), k) - 0.5;
        let from = mouth + Vec3::new(any(90), any(91), any(92)) * 0.16;
        air.bubbles.push(Bubble { from, born: now, size: 0.022 + 0.03 * (any(93) + 0.5) });
    }
    if want > 0.0 {
        air.beat -= clock.dt;
        if air.beat <= 0.0 {
            air.beat += 1.0 - 0.45 * want;
            sound.write(PlaySound { name: "heartbeat".into(), at: None, volume: 0.35 + 0.65 * want, pitch: 1.0 + 0.12 * want });
        }
    }
}

#[derive(Resource)]
pub(super) struct Beasts(pub [Beast; 2]);
impl Default for Beasts {
    fn default() -> Beasts {
        Beasts([Kind::Moray, Kind::Shark].map(Beast::new))
    }
}

/// The animals, and what one reads before they bite.
pub(super) fn prowl(
    clock: Res<Clock>,
    me: Me,
    mut beasts: ResMut<Beasts>,
    mut prompt: ResMut<Prompt>,
    (mut hurt, mut sound): (MessageWriter<Hurt>, MessageWriter<PlaySound>),
) {
    let Ok((who, body, _, swimmer)) = me.single() else { return };
    let chest = body.at + Vec3::Y * 1.2;
    let diver = swimmer.is_some_and(|s| s.way == Way::Under).then_some(chest);
    for beast in &mut beasts.0 {
        if !beast.wakes(chest) {
            continue;
        }
        if beast.step(clock.dt, diver) {
            let push = (chest - beast.at).normalize_or(Vec3::Y) * 3.0;
            // No wound is drawn and nobody is to blame.
            hurt.write(Hurt { who, by: None, amount: beast.harm(), how: Harm::Fall, at: chest, push });
            sound.write(PlaySound { name: "hit_bite".into(), at: Some(chest), volume: 0.8, pitch: 0.8 });
        } else if beast.anger > 0.3 {
            let text = match beast.kind {
                Kind::Moray => "A MORAY · KEEP AWAY FROM ITS HOLE",
                Kind::Shark => "A SHARK · SWIM ON OR KEEP TO THE BED",
            };
            prompt.offer(RANK + 1, text);
        }
    }
}
