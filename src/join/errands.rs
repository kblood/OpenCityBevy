//! Joins the people of the city who ask for something: the missions tell them how far the player is, and begin what they ask for;
//! their clothes, their boxes, their lights and their page on the phone are drawn by those who draw such things; and what they do for
//! the player is done by whoever owns it.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::*;
use oc_economy::{buildings, wants as economy};
use oc_errands::{
    people::{PEOPLE, who_asks},
    wants::*,
};
use oc_figures::wants::Colours;
use oc_missions::{plugin::Desk, wants as missions};

/// The id of their row on the phone.
const ROW: &str = "people";
/// The light over whoever has something to ask: small, and in the colour of the lamps in the windows.
const LIGHT: (f32, u32) = (0.16, 0xf0c86a);

pub struct ErrandsJoin;
impl Plugin for ErrandsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (story, clothes, row, opened).in_set(Between::Begin))
            .add_systems(Update, (begin, boxes, lights, marks, favours, gifts, back).in_set(Between::Answer));
    }
}

/// What the missions know of their quests: at once when a goal is reached, otherwise twice a second.
fn story(desk: Option<Res<Desk>>, step: Res<missions::Step>, clock: Res<Clock>, mut look: Local<f64>, mut story: ResMut<Story>) {
    let Some(desk) = desk else { return };
    let playing = (!step.mission.is_empty()).then(|| (step.mission.as_str(), step.goal));
    let same = story.playing.as_ref().map(|p| (p.0.as_str(), p.1)) == playing && story.quests.busy == desk.is_busy();
    if same && (0.0..0.5).contains(&(clock.seconds - *look)) {
        return;
    }
    *look = clock.seconds;
    let ours = |key: &&String| who_asks(key.split('/').next().unwrap_or_default()).is_some();
    let quests = Quests {
        done: desk.done.keys().filter(ours).cloned().collect(),
        open: PEOPLE.iter().flat_map(|p| p.quests).filter(|q| desk.offers(q.id)).map(|q| q.id.to_string()).collect(),
        busy: desk.is_busy(),
    };
    story.set_if_neq(Story { quests, playing: playing.map(|p| (p.0.to_string(), p.1)) });
}

fn begin(mut asked: MessageReader<Begin>, mut begin: MessageWriter<missions::Begin>) {
    begin.write_batch(asked.read().map(|b| missions::Begin { id: b.quest.into(), who: Some((b.who, oc_errands::plugin::OWNER)) }));
}

/// They wear the same when a mission brings them.
fn clothes(mut commands: Commands, new: Query<(Entity, &Looks), Added<Looks>>, mut made: MessageReader<MakePerson>) {
    let mission = made.read().filter(|m| m.owner == "missions");
    let theirs = mission.filter_map(|m| PEOPLE.iter().find(|p| p.seed == m.seed).map(|p| (m.entity, p.looks)));
    for (e, l) in new.iter().map(|(e, l)| (e, l.0)).chain(theirs) {
        commands.entity(e).try_insert(Colours { top: l.top, legs: l.legs, hat: l.hat });
    }
}

fn boxes(mut asked: MessageReader<Blocks>, mut build: MessageWriter<economy::Blocks>) {
    let one = |b: &Block| buildings::Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
    build.write_batch(asked.read().map(|b| economy::Blocks { key: b.key.clone(), blocks: b.blocks.iter().map(one).collect() }));
}

/// The missions write their rings anew each frame; ours come behind them.
fn lights(marks: Res<Marks>, mut rings: ResMut<missions::Rings>) {
    if !marks.0.is_empty() {
        rings.0.extend(marks.0.iter().map(|at| missions::Ring { at: *at, radius: LIGHT.0, colour: LIGHT.1 }));
    }
}

fn marks(mut asked: MessageReader<MarkMap>, mut marker: MessageWriter<oc_hud::wants::SetMarker>) {
    marker.write_batch(asked.read().map(|m| oc_hud::wants::SetMarker(Some(m.0))));
}

// ---- the phone ----------------------------------------------------------------------------------------------------------

/// The camera writes the rows of its own apps; ours is put back behind them.
fn row(ours: Res<PhoneRow>, mut phone: ResMut<missions::PhoneApps>) {
    let there = phone.0.iter().position(|r| r.id == ROW);
    if there.is_some() && !ours.is_changed() {
        return;
    }
    let row = missions::PhoneApp { id: ROW.into(), name: "People".into(), right: ours.right.clone(), note: ours.note.clone(), why: None };
    match there {
        Some(i) => phone.0[i] = row,
        None => phone.0.push(row),
    }
}
fn opened(mut opened: MessageReader<missions::AppOpened>, mut open: MessageWriter<OpenPhone>) {
    open.write_batch(opened.read().filter(|o| o.id == ROW).map(|_| OpenPhone));
}
fn back(mut to: MessageReader<ToPhone>, mut back: MessageWriter<missions::BackToPhone>) {
    back.write_batch(to.read().map(|_| missions::BackToPhone { id: ROW.into() }));
}

// ---- what they do for the player ----------------------------------------------------------------------------------------

fn favours(
    mut asked: MessageReader<Favoured>,
    (clock, wanted): (Res<Clock>, Res<Wanted>),
    mut cars: Query<&mut Vehicle>,
    mut clear: MessageWriter<oc_police::wants::ClearStars>,
    mut fix: MessageWriter<economy::Fix>,
    mut set: MessageWriter<economy::SetClock>,
) {
    for f in asked.read() {
        match *f {
            Favoured::Calm if wanted.stars <= 2 && !wanted.seen => _ = clear.write(oc_police::wants::ClearStars),
            Favoured::Calm => {}
            Favoured::Mend(car) => {
                if let Ok(mut v) = cars.get_mut(car) {
                    (v.shape, v.on_fire) = (1.0, false);
                    fix.write(economy::Fix { car, paint: None });
                }
            }
            Favoured::Hours(hours) => {
                let hour = clock.hour + hours;
                set.write(economy::SetClock { day: clock.day + (hour / 24.0) as u32, hour: hour.rem_euclid(24.0) });
            }
        }
    }
}

fn gifts(gifts: Res<Gifts>, mut lungs: ResMut<oc_water::wants::Lungs>, mut rebate: ResMut<economy::Rebate>) {
    if gifts.is_changed() {
        lungs.set_if_neq(oc_water::wants::Lungs(gifts.lungs));
        rebate.set_if_neq(economy::Rebate(gifts.rebate));
    }
}
