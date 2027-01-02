//! The rescue services' stretcher, hose, water and cable, for the others: written down on this machine's own as they are, and
//! put on the puppets of another's, from which they are drawn as ever.

use crate::join::rescue::LaidLooks;
use bevy::prelude::*;
use oc_contract::{Body, Owner, Phase};
use oc_figures::plugin::Drawn as Figure;
use oc_net::{
    mirrors::{MirrorsSystems, NET, Thing, Tie},
    protocol::{Bond, ShownTie, ThingKind},
    puppets::Puppet,
    seam,
};
use oc_rescue::wants::{Bar, Lifts, Nozzle, Stretcher, Stuff};

/// A piece of hose or water shorter than this is not seen, and is not told of.
const NOTHING: f32 = 0.05;
const WHOLE: f32 = ShownTie::WHOLE as f32;
const STUFF: [Stuff; 3] = [Stuff::Hose, Stuff::Water, Stuff::Cable];

pub(super) struct ThingsPlugin;

impl Plugin for ThingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, write.run_if(not(seam::alone)).after(Phase::Show).before(MirrorsSystems));
        // Before they are drawn, which looks for what is new in the same frame.
        app.add_systems(Update, put_on.run_if(not(seam::alone)).after(Phase::React).before(Phase::Show));
    }
}

type Things<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static Body>,
        Option<&'static Owner>,
        Option<&'static Stretcher>,
        Option<&'static Lifts>,
        Option<&'static oc_rescue::wants::Loads>,
        Option<&'static Nozzle>,
        Option<&'static Bar>,
        Option<&'static Thing>,
    ),
    (Without<Puppet>, Or<(With<Stretcher>, With<Nozzle>, With<Bar>)>),
>;

/// Rounded, so that what trembles is not told again and again.
fn tidy(v: Vec3) -> Vec3 {
    (v * 20.0).round() / 20.0
}

fn write(mut commands: Commands, things: Things, figures: Query<&Figure>) {
    for (entity, body, owner, stretcher, lifts, loads, nozzle, bar, was) in &things {
        // Given away, and not yet heard of from whoever has it.
        if owner.is_some_and(|o| o.0 == NET) {
            continue;
        }
        let place = body.map(|b| (b.at, b.yaw));
        let now = if let Some(bed) = stretcher {
            let Some((at, yaw)) = loads.map(|l| (l.at, l.yaw)).or(place) else { continue };
            let before = was.and_then(|w| w.tie.as_ref());
            let share = match lifts {
                _ if bed.loaded => ShownTie::WHOLE,
                Some(l) => (l.share.clamp(0.0, 1.0) * WHOLE).min(WHOLE - 1.0) as u8,
                None => 0,
            };
            let who = lifts.map(|l| l.who).or(bed.who).or_else(|| before.and_then(|t| t.who));
            // Their looks are asked while they are there to be looked at.
            let looks = who.and_then(|w| figures.get(w).ok()).map(|f| *f.looks()).or_else(|| before.and_then(|t| t.looks));
            let tie = (who.is_some() || looks.is_some()).then_some(Tie { bond: Bond::Lies, who, share, looks });
            Thing { at, yaw, kind: ThingKind::Stretcher { covered: bed.covered }, tie }
        } else if let Some(nozzle) = nozzle {
            let Some((at, yaw)) = place else { continue };
            Thing { at, yaw, kind: ThingKind::Nozzle { open: nozzle.open, up: nozzle.up }, tie: None }
        } else if let Some(bar) = bar {
            let span = bar.to - bar.from;
            if span.length() < NOTHING {
                if was.is_some() {
                    commands.entity(entity).try_remove::<Thing>();
                }
                continue;
            }
            let of = STUFF.iter().position(|s| *s == bar.of).unwrap_or(0) as u8;
            Thing { at: bar.from, yaw: 0.0, kind: ThingKind::Bar { of, thick: bar.thick, span: tidy(span) }, tie: None }
        } else {
            continue;
        };
        if was != Some(&now) {
            commands.entity(entity).try_insert(now);
        }
    }
}

fn put_on(
    mut commands: Commands,
    things: Query<(Entity, &Thing, &Body, Option<&Stretcher>, Option<&Nozzle>, Option<&Bar>, Has<Lifts>), With<Puppet>>,
) {
    for (entity, thing, body, stretcher, nozzle, bar, lifted) in &things {
        let mut it = commands.entity(entity);
        match &thing.kind {
            ThingKind::Stretcher { covered } => {
                let tie = thing.tie.as_ref();
                let loaded = tie.is_some_and(|t| t.share >= ShownTie::WHOLE);
                let now = Stretcher { loaded, who: tie.and_then(|t| t.who), covered: *covered };
                if stretcher != Some(&now) {
                    if let Some(looks) = tie.and_then(|t| t.looks) {
                        it.try_insert(LaidLooks(looks));
                    }
                    it.try_insert(now);
                }
                let lifting = tie.filter(|t| t.share > 0 && !loaded).and_then(|t| Some((t.who?, f32::from(t.share) / WHOLE)));
                if let Some((who, share)) = lifting {
                    it.try_insert(Lifts { who, share });
                } else if lifted {
                    it.try_remove::<Lifts>();
                }
            }
            ThingKind::Nozzle { open, up } => {
                let now = Nozzle { open: *open, up: *up };
                if nozzle != Some(&now) {
                    it.try_insert(now);
                }
            }
            ThingKind::Bar { of, thick, span } => {
                let of = STUFF[usize::from(*of).min(STUFF.len() - 1)];
                let now = Bar { from: body.at, to: body.at + *span, thick: *thick, of };
                if bar != Some(&now) {
                    it.try_insert(now);
                }
            }
            // The figures draw a loose thing by its name; nothing of the game's makes one that travels yet.
            ThingKind::Loose(_) => {}
        }
    }
}
