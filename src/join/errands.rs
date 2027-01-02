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
use oc_figures::wants::{Colours, Hair};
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
        if let Some(hair) = l.hair {
            commands.entity(e).try_insert(Hair(hair));
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::{
        collide::{Kind as Solid, Obb, World as Solids},
        export::City,
    };
    use oc_errands::people::Person as Named;
    use oc_figures::{
        looks::Looks as Worn,
        plugin::{Drawn, FiguresPlugin},
    };
    use std::{path::PathBuf, sync::Arc};

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).init_resource::<Assets<Mesh>>();
        app.add_message::<Hurt>().add_message::<Fired>().add_message::<Attack>().add_message::<MakePerson>();
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        let ground = Obb::new(Vec3::NEG_Y, Vec3::new(400.0, 2.0, 400.0), 0.0, 0.0, Solid::Solid);
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![ground])), folder: PathBuf::new() })
            .insert_resource(Clock { dt: 1.0 / 60.0, ..default() })
            .insert_resource(View { eye: Vec3::new(0.0, 2.0, -6.0), forward: Vec3::Z })
            .add_plugins(FiguresPlugin)
            .add_systems(Update, clothes);
        app
    }

    /// A mission brings a person the way the game does: the person is made and drawn first, from their seed, and the mission's word on
    /// how they dress comes a frame later.
    fn made(app: &mut App, who: &Named) -> Entity {
        let at = Vec3::new(2.0, 0.0, 2.0);
        app.world_mut().spawn((Person { role: Role::Story, seed: who.seed }, Body { at, ..default() })).id()
    }

    fn say_dress(app: &mut App, entity: Entity, who: &Named) {
        let at = Vec3::new(2.0, 0.0, 2.0);
        app.world_mut().write_message(MakePerson {
            entity,
            owner: oc_missions::plugin::MISSIONS,
            role: Role::Story,
            seed: who.seed,
            at,
            yaw: 0.0,
        });
    }

    fn worn(app: &App, e: Entity) -> Worn {
        *app.world().get::<Drawn>(e).expect("drawn").looks()
    }

    /// Whether what they wear is what the errands say they wear: the top, the legs, the cap only if there is one, and the hair where
    /// it is written.
    fn as_written(worn: &Worn, who: &Named) -> Result<(), String> {
        let hat = worn.hat.map(|h| h.colour);
        let hair = who.looks.hair.is_none_or(|h| h == worn.hair);
        if worn.cloth != who.looks.top || worn.leg_cloth != who.looks.legs || hat != who.looks.hat || !hair {
            return Err(format!(
                "{} wears top {:#08x} legs {:#08x} cap {:?} hair {:#08x}, written top {:#08x} legs {:#08x} cap {:?} hair {:?}",
                who.name, worn.cloth, worn.leg_cloth, hat, worn.hair, who.looks.top, who.looks.legs, who.looks.hat, who.looks.hair
            ));
        }
        Ok(())
    }

    #[test]
    fn agatha_wears_what_the_errands_say_and_no_cap() {
        let mut app = game();
        let who = *PEOPLE.iter().find(|p| p.id == "agatha").expect("Agatha is an errand person");
        let agatha = made(&mut app, who);
        app.update();
        say_dress(&mut app, agatha, who);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(as_written(&worn(&app, agatha), who), Ok(()));
    }

    #[test]
    fn agatha_has_grey_hair_and_no_cap_whatever_the_seed_dyes() {
        let mut app = game();
        let who = *PEOPLE.iter().find(|p| p.id == "agatha").expect("Agatha is an errand person");
        let agatha = made(&mut app, who);
        app.update();
        say_dress(&mut app, agatha, who);
        for _ in 0..3 {
            app.update();
        }
        let worn = worn(&app, agatha);
        assert!(worn.hat.is_none(), "no cap: {:?}", worn.hat);
        assert_eq!(worn.hair, 0xb4b2ae, "grey hair as written, not the seed's teal");
    }

    #[test]
    fn every_errand_person_wears_what_is_written() {
        let mut app = game();
        let all: Vec<(Entity, &Named)> = PEOPLE.iter().map(|p| (made(&mut app, p), *p)).collect();
        app.update();
        for (e, p) in &all {
            say_dress(&mut app, *e, p);
        }
        for _ in 0..3 {
            app.update();
        }
        let wrong: Vec<String> = all.iter().filter_map(|(e, p)| as_written(&worn(&app, *e), p).err()).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
