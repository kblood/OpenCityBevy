//! Joins the birds: the moving water, who swims, the birds of the other animals, aircraft, the phone with its camera, what
//! stands about for them, and the city's material.

use super::solids::key;
use crate::{core::Between, look::Retro, stage::Stage};
use bevy::prelude::*;
use oc_animals::{creature::Kind, plugin::Zoo};
use oc_army::wants::Gunship;
use oc_birds::wants::{BirdMesh, BookShut, Flyers, InView, InWater, OnPhone, OpenBook, Others, Snap, Solids, Swell};
use oc_camera::{pose::ahead, wants as camera};
use oc_chat::{talk::Tip, wants::Known};
use oc_contract::{Body, Phase, Player, Town};
use oc_missions::wants::{AppOpened, BackToPhone, PhoneApp, PhoneApps};
use oc_police::wants::Helicopter;
use oc_vehicles::wants::ChangeSolids;
use oc_water::{swim::Swimmer, water::Sea};
use std::sync::Arc;

/// Our app on the phone.
const APP: &str = "birds";

pub struct BirdsJoin;
impl Plugin for BirdsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, tip)
            .add_systems(Update, (water, others, stands, shut, scenery).in_set(Between::Begin))
            // The camera writes its own rows first.
            .add_systems(Update, row.after(Between::Begin).before(Phase::Think))
            .add_systems(Update, (opened, snap).in_set(Between::Answer))
            .add_systems(Update, clothe.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// People in the street know who stands at the lake.
fn tip(mut known: ResMut<Known>) {
    let text = "Somebody called Marten counts birds at the lake, west of the jetty. Pays for it, too. For looking!".into();
    known.tips.push(Tip { text, at: Some(Vec2::new(-206.0, 562.0)) });
}

fn water(sea: Option<Res<Sea>>, mut swell: ResMut<Swell>, mut wet: ResMut<InWater>, me: Query<Has<Swimmer>, With<Player>>) {
    if let Some(sea) = sea {
        let sea = *sea;
        swell.0 = Some(Arc::new(move |p| sea.surface(p).map_or(-100.0, |s| s.height)));
    }
    wet.set_if_neq(InWater(me.single().unwrap_or(false)));
}

/// The birds of the animals, for the book, and what flies and is no vehicle.
fn others(
    zoo: Res<Zoo>,
    mut others: ResMut<Others>,
    mut flyers: ResMut<Flyers>,
    copters: Query<(&Body, &Helicopter)>,
    ships: Query<&Body, With<Gunship>>,
) {
    let page = |kind: Kind| ["pigeon", "gull", "pelican", "heron"].into_iter().find(|name| *name == kind.name());
    others.0.clear();
    others.0.extend(zoo.fauna.iter().flat_map(|f| f.all()).filter_map(|c| Some((page(c.kind)?, c.at + Vec3::Y * 0.15))));
    flyers.0.clear();
    flyers.0.extend(copters.iter().filter(|c| c.1.turns).map(|c| c.0).chain(&ships).map(|b| (b.at, b.velocity)));
}

/// The tubs, the board and the telescope among the city's solids.
fn stands(town: Option<Res<Town>>, solids: Res<Solids>, mut there: Local<usize>, mut change: MessageWriter<ChangeSolids>) {
    if town.is_some_and(|t| t.is_changed()) {
        // Another city has none of the old ones.
        *there = 0;
    }
    if !solids.is_changed() {
        return;
    }
    change.write_batch((solids.0.len()..*there).map(|i| ChangeSolids::Remove { key: key("birds", i) }));
    change.write_batch(solids.0.iter().enumerate().map(|(i, solid)| ChangeSolids::Put { key: key("birds", i), solid: *solid }));
    *there = solids.0.len();
}

/// What stands before the phone's camera, for the words under a picture. Others may have written there, too.
fn scenery(in_view: Res<InView>, mut wild: ResMut<camera::Wildlife>, mut ours: Local<usize>) {
    if !in_view.is_changed() {
        return;
    }
    // Ours are the last ones.
    let keep = wild.0.len().saturating_sub(*ours);
    wild.0.truncate(keep);
    let named = |name: &str| format!("{} {name}", if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" });
    wild.0.extend(in_view.0.iter().map(|(name, at)| (named(name), *at)));
    *ours = in_view.0.len();
}

// ---- the phone ----------------------------------------------------------------------------------------------------------

/// The bird book stands on the phone as soon as the player has one.
fn row(ours: Res<OnPhone>, mut phone: ResMut<PhoneApps>) {
    let there = phone.0.iter().position(|a| a.id == APP);
    match (&ours.0, there) {
        (Some(right), Some(i)) if phone.0[i].right == *right => {}
        (Some(right), Some(i)) => phone.0[i].right.clone_from(right),
        (Some(right), None) => {
            let note = "Look at a bird until you are sure, or take its picture".into();
            phone.0.push(PhoneApp { id: APP.into(), name: "Bird book".into(), right: right.clone(), note, why: None });
        }
        (None, Some(i)) => _ = phone.0.remove(i),
        (None, None) => {}
    }
}

fn opened(mut opened: MessageReader<AppOpened>, mut open: MessageWriter<OpenBook>) {
    open.write_batch(opened.read().filter(|o| o.id == APP).map(|_| OpenBook));
}

fn shut(mut shut: MessageReader<BookShut>, mut back: MessageWriter<BackToPhone>) {
    back.write_batch(shut.read().map(|_| BackToPhone { id: APP.into() }));
}

/// A picture with the phone in hand counts for the book. Photo mode, in which the world stands still, does not.
fn snap(mut take: MessageReader<camera::Take>, lens: Res<camera::Lens>, mut snaps: MessageWriter<Snap>) {
    if take.read().count() > 0
        && let Some(at) = lens.0.filter(|at| at.hour.is_none())
    {
        snaps.write(Snap { eye: at.eye, forward: ahead(at.yaw, at.pitch), fov: at.fov });
    }
}

fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<BirdMesh>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(crate::look::furred(&stage.retro));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_book_stands_on_the_phone_beside_the_apps_of_others() {
        let mut app = App::new();
        app.init_resource::<OnPhone>().insert_resource(PhoneApps(vec![PhoneApp { id: "camera".into(), ..default() }]));
        let rows = |app: &mut App, right: Option<&str>| {
            app.insert_resource(OnPhone(right.map(Into::into)));
            app.world_mut().run_system_once(row).unwrap();
            app.world().resource::<PhoneApps>().0.iter().map(|a| (a.id.clone(), a.right.clone())).collect::<Vec<_>>()
        };
        assert_eq!(rows(&mut app, None).len(), 1);
        assert_eq!(rows(&mut app, Some("1 of 23")).last().unwrap(), &(APP.to_string(), "1 of 23".to_string()));
        assert_eq!(rows(&mut app, Some("2 of 23")).len(), 2);
        assert_eq!(rows(&mut app, None).len(), 1);
    }

    /// Whatever else is built: the lamps on which the parrot waits stand where its story has them.
    #[test]
    fn the_lost_parrots_lamps_stand_in_the_city() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("graph.json").is_file() {
            eprintln!("skipped: no city at {}", folder.display());
            return;
        }
        let city = oc_city::export::City::read(&folder).unwrap();
        for at in oc_birds::places::LOST {
            let lamps = city.tiles.iter().flat_map(|t| &t.lamps);
            let nearest = lamps.map(|l| Vec2::new(l.x, l.z).distance(at)).fold(f32::MAX, f32::min);
            assert!(nearest < 0.1, "the nearest lamp stands {nearest} m from {at}");
        }
    }

    #[test]
    fn a_picture_is_named_after_the_bird_and_others_keep_theirs() {
        let mut app = App::new();
        app.insert_resource(camera::Wildlife(vec![("a cat".into(), Vec3::ZERO)])).init_resource::<InView>().add_systems(Update, scenery);
        for seen in [vec![("owl", Vec3::X), ("duck", Vec3::Y)], vec![("swan", Vec3::Z)]] {
            app.insert_resource(InView(seen));
            app.update();
        }
        let names: Vec<&str> = app.world().resource::<camera::Wildlife>().0.iter().map(|w| w.0.as_str()).collect();
        assert_eq!(names, ["a cat", "a swan"]);
    }
}
