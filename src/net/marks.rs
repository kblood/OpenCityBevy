//! Dents, broken glass and lamps, tyres, and open doors, bonnets and boots: written down on this machine's own cars for the
//! others, and put on their puppets as the keeper says.

use bevy::prelude::*;
use oc_bodywork::{
    SLOTS,
    swing::Hold,
    wants::{OpenPanel, Panels},
};
use oc_contract::{Cast, Owner, Phase};
use oc_net::{
    mirrors::{Marked, MirrorsSystems, NET},
    protocol::Marks,
    seam,
};
use oc_vehicles::damage::{Damage, Stage};

const WHOLE: f32 = 500.0;
const WEAR: f32 = 50.0;
const AIR: f32 = 8.0;
/// So long a puppet's panel stays held after the last word that somebody holds it.
const HOLDS: f32 = 0.3;
/// Longer than anybody's getting in or out holds a door: what is left over from before the car was the keeper's.
const LEFT_OVER: f32 = 1.0;

pub(super) struct MarksPlugin;

impl Plugin for MarksPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<OpenPanel>();
        app.add_systems(Update, write.run_if(not(seam::alone)).after(Phase::Show).before(MirrorsSystems));
        // After the vehicles' crate has had its own idea of a puppet's damage, and before it is drawn.
        app.add_systems(Update, put_on.run_if(not(seam::alone)).after(Phase::React).before(Phase::Show));
    }
}

fn step(x: f32, of: f32) -> u16 {
    (x * of).round() as u16
}

/// The damage's part of the marks; nothing is open.
fn of(d: &Damage) -> Marks {
    Marks {
        health: step(d.health, WHOLE),
        engine: step(d.engine, WHOLE),
        stage: d.stage,
        sides: d.sides.map(|s| step(s, WEAR) as u8),
        dents: d.dents.clone(),
        glass: d.glass,
        lamps: d.lamps,
        breaks: d.breaks,
        tyres: d.tyres.0.map(|t| [step(t.damage, AIR) as u8, step(t.loss, AIR) as u8]),
        ..default()
    }
}

fn panels_of(p: &Panels, m: &mut Marks) {
    for (slot, panel) in p.all.iter().enumerate() {
        let bit = 1 << slot;
        m.loose |= if panel.hold == Hold::Loose { bit } else { 0 };
        m.torn |= if panel.hold == Hold::Torn { bit } else { 0 };
        m.held |= if panel.held > 0.0 { bit } else { 0 };
        m.ajar |= if panel.ajar { bit } else { 0 };
    }
}

type Own = (Entity, &'static Damage, Option<&'static Panels>, Option<&'static Owner>, Option<&'static mut Marked>);

fn write(mut commands: Commands, mut cars: Query<Own, Without<Cast>>) {
    for (car, damage, panels, owner, marked) in &mut cars {
        if owner.is_some_and(|o| o.0 == NET) {
            continue;
        }
        let mut now = of(damage);
        if let Some(p) = panels {
            panels_of(p, &mut now);
        }
        match marked {
            Some(mut was) => {
                if was.0 != now {
                    was.0 = now;
                }
            }
            None => _ = commands.entity(car).try_insert(Marked(now)),
        }
    }
}

/// What of the keeper's damage a puppet takes. It never burns towards a blast, dies or becomes a wreck here: the vehicles' crate
/// would then turn its riders out and take it from its keeper.
fn safe(marks: &Marks) -> Marks {
    Marks {
        health: marks.health.max(1),
        engine: marks.engine.min(WHOLE as u16 - 1),
        stage: marks.stage.min(Stage::Dark),
        loose: 0,
        torn: 0,
        held: 0,
        ajar: 0,
        ..marks.clone()
    }
}

fn take(d: &mut Damage, m: &Marks) {
    let looked = (d.dents != m.dents, d.glass, d.lamps, d.breaks, d.stage);
    (d.health, d.engine, d.stage) = (f32::from(m.health) / WHOLE, f32::from(m.engine) / WHOLE, m.stage);
    d.sides = m.sides.map(|s| f32::from(s) / WEAR);
    d.dents.clone_from(&m.dents);
    (d.glass, d.lamps, d.breaks) = (m.glass, m.lamps, m.breaks);
    for (tyre, [damage, loss]) in d.tyres.0.iter_mut().zip(m.tyres) {
        (tyre.damage, tyre.loss) = (f32::from(damage) / AIR, f32::from(loss) / AIR);
    }
    if looked != (false, d.glass, d.lamps, d.breaks, d.stage) {
        // So that the body and the paint are made again.
        d.version += 1;
    }
}

type Puppet = (Entity, &'static Marked, &'static Owner, &'static mut Damage, Option<&'static mut Panels>);

fn put_on(mut cars: Query<Puppet>, mut open: MessageWriter<OpenPanel>) {
    for (car, marked, owner, mut damage, panels) in &mut cars {
        if owner.0 != NET {
            continue;
        }
        let m = &marked.0;
        let want = safe(m);
        if of(&damage) != want {
            take(&mut damage, &want);
        }
        // The fire and the wreck it cannot have, so it has their soot instead. The flames come with the keeper's effects.
        let burnt = match m.stage {
            Stage::Wreck => 1.0,
            Stage::Fire => 0.3,
            _ => 0.0,
        };
        if damage.burnt != burnt {
            damage.burnt = burnt;
        }
        let Some(mut panels) = panels else {
            let any = m.loose | m.torn | m.held | m.ajar;
            open.write_batch((0..SLOTS).filter(|s| any & (1 << s) != 0).map(|slot| OpenPanel { car, slot, seconds: 0.0 }));
            continue;
        };
        for slot in 0..SLOTS {
            let bit = 1 << slot;
            let hold = if m.torn & bit != 0 {
                Hold::Torn
            } else if m.loose & bit != 0 {
                Hold::Loose
            } else {
                Hold::Shut
            };
            let (held, ajar) = (m.held & bit != 0, m.ajar & bit != 0);
            let now = panels.all[slot];
            let stale = !held && now.held > LEFT_OVER;
            if now.hold != hold || now.ajar != ajar || stale || held && now.held < HOLDS {
                let panel = &mut panels.all[slot];
                (panel.hold, panel.ajar) = (hold, ajar);
                if held {
                    panel.held = panel.held.max(HOLDS);
                } else if stale {
                    panel.held = 0.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
