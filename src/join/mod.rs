//! Joins the systems to each other. A system knows only the contract; what one offers beyond it, and another needs, is copied
//! here. Nothing here decides anything about the game.

use crate::{core::Between, game::Game};
use bevy::prelude::*;
use oc_contract::*;

pub mod air;
pub mod animals;
pub mod arms;
pub mod army;
pub mod bay;
pub mod beasts;
pub mod birds;
pub mod bodywork;
pub mod boost;
pub mod build;
pub mod burgle;
pub mod camera;
pub mod cash;
pub mod chart;
pub mod chat;
pub mod citylife;
pub mod closed;
pub mod copter;
pub mod custody;
pub mod customers;
pub mod cycling;
pub mod den;
pub mod doors;
#[cfg(not(target_arch = "wasm32"))]
pub mod dualsense;
pub mod dunstable;
pub mod encounters;
pub mod errands;
pub mod estate;
pub mod farm;
pub mod feelmix;
pub mod fight;
#[cfg(test)]
mod fill;
pub mod finds;
pub mod firms;
pub mod fuel;
pub mod gators;
pub mod guard;
pub mod horses;
pub mod hunting;
pub mod lamplight;
pub mod lately;
pub mod laundry;
pub mod laundry_bag;
pub mod laundry_box;
pub mod laundry_road;
pub mod laundry_runs;
pub mod leisure;
pub mod lifts;
pub mod marks;
pub mod partner;
pub(crate) mod pilots;
#[cfg(test)]
mod places;
pub mod plenty;
pub mod replay;
pub mod rescue;
pub mod rewatch;
pub mod rob;
pub mod rooms;
pub mod rumble;
pub mod saves;
pub mod scenes;
pub mod sealife;
#[cfg(test)]
mod seaplane;
pub mod shapes;
#[cfg(test)]
mod signs;
pub mod sitting;
pub mod solids;
pub mod stops;
pub mod tactics;
pub mod talk;
pub mod tally;
pub mod taxi;
pub mod theft;
pub mod tools;
pub mod transit;
pub mod tuned;
pub mod turf;
pub mod voices;
pub mod wardrobe;
pub mod water;
pub mod whistle;
pub mod wildlife;
pub mod wilds;
pub mod winter;
pub mod workshop;
pub mod zoo;

/// All joins but the drawing, which is [`shapes::ShapesPlugin`]. Add it after the systems.
pub struct JoinPlugin {
    /// Where the games are saved: the same folder the economy has.
    pub saves: oc_economy::save::Store,
}
impl Plugin for JoinPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(bodywork::BodyworkJoin);
        app.add_plugins(wilds::WildsJoin);
        app.add_plugins(arms::ArmsJoin);
        app.add_plugins(rescue::RescueJoin);
        app.add_plugins(camera::CameraJoin);
        app.add_plugins(encounters::EncountersJoin);
        app.add_plugins(animals::AnimalsJoin);
        app.add_plugins(finds::FindsJoin);
        app.add_plugins(transit::TransitJoin);
        app.add_plugins(leisure::LeisureJoin);
        app.add_plugins(laundry::LaundryJoin).add_plugins(laundry_bag::LaundryBagPlugin);
        // The money boxes come with the laundry runs: only where `early()` is.
        if crate::systems::early_in(app) {
            app.add_plugins(laundry_box::LaundryBoxJoin);
        }
        // The runs act out the laundry's couriers and raids: a work in progress, so only where `early()` is (see `systems.rs`).
        if crate::systems::early_in(app) {
            app.add_plugins(laundry_runs::LaundryRuns);
        }
        app.add_plugins((
            theft::TheftJoin,
            rob::RobJoin,
            guard::GuardJoin,
            customers::CustomersJoin,
            burgle::BurgleJoin,
            tools::ToolsJoin,
            firms::FirmsJoin,
        ));
        app.add_plugins(beasts::BeastsJoin);
        app.add_plugins(gators::GatorsJoin);
        app.add_plugins(sealife::SealifeJoin);
        app.add_plugins(plenty::PlentyJoin);
        app.add_plugins(winter::WinterJoin);
        app.add_plugins(custody::CustodyJoin);
        app.add_plugins(turf::TurfJoin);
        app.add_plugins((doors::DoorsJoin, closed::ClosedJoin, sitting::SittingJoin, partner::PartnerJoin, lifts::LiftsJoin));
        app.add_plugins((fuel::FuelJoin, cash::CashJoin, lately::LatelyJoin, build::BuildJoin));
        app.add_plugins((water::WaterJoin, army::ArmyJoin, bay::BayJoin))
            .insert_resource(chart::chart())
            .insert_resource(saves::Slots(self.saves.clone()))
            .init_resource::<saves::Fresh>()
            .init_resource::<talk::Taken>()
            .insert_resource(oc_economy::plugin::ParkCars(false))
            .insert_resource(oc_vehicles::wants::TrafficMinds)
            .add_systems(
                Update,
                (
                    (talk::walk_lights, talk::sky_lights, talk::red_lanes).run_if(resource_exists::<Town>),
                    (
                        talk::crossing_calls,
                        talk::shots,
                        talk::reports,
                        talk::stars,
                        talk::air_unit,
                        talk::cuffs,
                        talk::spikes,
                        talk::fires,
                        talk::race_street,
                        talk::occupied,
                    ),
                    (
                        talk::thunder,
                        talk::wields,
                        (
                            copter::news,
                            copter::hits,
                            talk::sleep,
                            talk::uniforms,
                            den::ask,
                            den::answer,
                            den::klaxon,
                            den::burdens,
                            den::unarmed,
                            den::laden,
                            den::armed,
                        ),
                        (talk::radio, talk::news, talk::fitted),
                        talk::volumes,
                        talk::pad,
                    ),
                    talk::keepers.run_if(resource_exists::<Town>),
                    (saves::new_game.run_if(not(oc_net::seam::guest)), saves::load_slot.run_if(not(oc_net::seam::guest)), saves::set_clock)
                        .chain()
                        .run_if(resource_exists::<Town>),
                    saves::book,
                )
                    .in_set(Between::Begin),
            )
            .add_systems(
                Update,
                (
                    (solids::blocks, solids::change, solids::posts, rooms::solids, air::solids).chain().in_set(Between::Answer),
                    (air::camera, air::riders, air::hums, air::instruments).in_set(Phase::Move).after(oc_air::plugin::Air::Moves),
                    (talk::thefts, talk::rams, talk::car_aims).in_set(Phase::React),
                    fight::fire_back.in_set(Phase::Think),
                    fight::behind_cover.in_set(Phase::Move),
                    (talk::one_purse, talk::things).chain().in_set(Phase::Show).run_if(resource_exists::<Town>),
                    (talk::curtain, talk::watch).in_set(Phase::Show),
                    talk::gear.in_set(Phase::Show).run_if(resource_exists::<Town>),
                ),
            )
            .add_systems(Update, estate::story_end.in_set(Between::Begin))
            .insert_resource(chat::known())
            .add_systems(
                Update,
                (chat::street.in_set(Between::Begin), chat::outcome.in_set(Between::Answer), chat::glances.in_set(Between::Answer)),
            )
            .add_message::<bevy::input::gamepad::GamepadRumbleRequest>()
            .add_systems(Update, rumble::rumble.in_set(Phase::Show).run_if(resource_exists::<Game>))
            .add_systems(Update, (talk::field_of_view, talk::chosen_views).in_set(Between::Begin).run_if(resource_exists::<Game>))
            .add_systems(Update, (tally::record, marks::names, talk::calling).in_set(Phase::Show))
            .add_systems(Startup, air::lamps)
            .init_resource::<rooms::Rooms>()
            .init_resource::<solids::Hidden>()
            .init_resource::<solids::Dark>();
        app.add_plugins((workshop::WorkshopJoin, boost::BoostJoin));
        app.add_plugins(citylife::CitylifeJoin);
        // The DualSense flag is read by the rumble on every target; the pad itself only exists on native.
        app.init_resource::<DualSense>();
        // What the player feels, for the pad's motors and a plain gamepad alike; it stands still with the game.
        app.add_plugins(feelmix::FeelMixJoin);
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(dualsense::DualSenseJoin);
        app.add_plugins(errands::ErrandsJoin);
        app.add_plugins(dunstable::DunstableJoin);
        app.add_plugins(cycling::CyclingJoin);
        app.add_plugins(wardrobe::WardrobeJoin);
        app.add_plugins(tactics::TacticsJoin);
        app.add_plugins(horses::HorsesJoin);
        app.add_plugins(whistle::WhistleJoin);
        app.add_plugins(farm::FarmJoin);
        app.add_plugins(scenes::ScenesJoin);
        app.add_plugins(birds::BirdsJoin);
        app.add_plugins(wildlife::WildlifeJoin);
        app.add_plugins(hunting::HuntingJoin);
        app.add_plugins(zoo::ZooJoin);
        app.add_plugins(taxi::TaxiJoin);
        app.add_plugins(voices::VoicesJoin);
        app.add_plugins(stops::StopsJoin);
        app.add_plugins(replay::ReplayJoin);
        app.add_plugins(rewatch::RewatchJoin);
    }
}
