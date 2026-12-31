//! The systems that make the city live, in the order their plugins are added, and what joins them. The order inside a frame comes
//! from [`Phase`](oc_contract::Phase), not from here.

use crate::{join::JoinPlugin, timetable};
use bevy::prelude::*;
use oc_economy::save::Store;
use std::path::PathBuf;

/// The sea's swell for the season, every frame: 1 while the seasons are off (see `early()`).
fn season_swell(
    clock: Res<oc_contract::Clock>,
    on: Res<oc_hud::settings::SeasonsOn>,
    settings: Res<oc_hud::settings::Settings>,
    mut swell: ResMut<oc_water::plugin::SeaSwell>,
) {
    let value = oc_sky::season::swell(on.0, clock.day, clock.hour, settings.season);
    if swell.0 != value {
        swell.0 = value;
    }
}

/// The sand between the quay and the edge of the chart, from the north to the mole: where the season thins or fills the crowd.
const BEACH: (Vec2, Vec2) =
    (Vec2::new(oc_water::water::QUAY, oc_water::water::NORTH), Vec2::new(oc_water::water::EDGE, oc_water::water::MOLE));

/// The beach's share of the usual crowd for the season, every frame: 1 while the seasons are off (see `early()`).
fn season_beach(
    clock: Res<oc_contract::Clock>,
    on: Res<oc_hud::settings::SeasonsOn>,
    settings: Res<oc_hud::settings::Settings>,
    mut beach: ResMut<oc_people::population::Beach>,
) {
    let share = oc_sky::season::beach_share(on.0, clock.day, settings.season);
    if beach.share != share {
        beach.share = share;
    }
}

/// The season the settings ask for, copied to the sky every frame (an index into `oc_sky::season::LOCKS`).
fn season_lock(settings: Res<oc_hud::settings::Settings>, mut seasons: ResMut<oc_sky::plugin::Seasons>) {
    if seasons.lock != settings.season {
        seasons.lock = settings.season;
    }
}

/// Whether what is not ready for players yet is in the game: the building plots, the hacking and the laundry. In every debug build and test, and in a
/// release build started with `OPENCITY_EARLY=1`, as the plays of those lanes are. Take a plugin out of here when it is ready.
pub fn early() -> bool {
    cfg!(debug_assertions) || oc_platform::env::var("OPENCITY_EARLY").is_ok_and(|v| v == "1")
}

/// For the pictures of each season: `OPENCITY_SEASON=Autumn` locks the season on the first frame (the play script sets the hour). Without
/// it nothing is read, so a player never sees it.
fn picture_start(mut done: Local<bool>, mut settings: ResMut<oc_hud::settings::Settings>) {
    if *done {
        return;
    }
    *done = true;
    if let Ok(name) = oc_platform::env::var("OPENCITY_SEASON")
        && let Some(index) = oc_sky::season::LOCKS.iter().position(|lock| lock.eq_ignore_ascii_case(&name))
    {
        settings.season = index;
    }
}

pub struct SystemsPlugin {
    /// The game's `assets` folder.
    pub assets: PathBuf,
    /// Where the games are saved; `None` is the player's own folder.
    pub saves: Option<Store>,
}

impl Plugin for SystemsPlugin {
    fn build(&self, app: &mut App) {
        timetable::claim(app, "core");
        app.insert_resource(oc_hud::wants::GameVersion(env!("CARGO_PKG_VERSION").into()));
        // The seasons are a work in progress: off in a release build, on wherever `early()` is. Off, the sky is the old one.
        let on = early();
        app.insert_resource(oc_hud::settings::SeasonsOn(on))
            .insert_resource(oc_sky::plugin::Seasons { on, lock: 0 })
            .insert_resource(oc_people::population::Beach { min: BEACH.0, max: BEACH.1, share: 1.0 })
            .add_systems(Update, (season_lock, season_swell, season_beach, picture_start));
        // One plugin after the other, so that the time table knows whose systems are whose. Brackets may group them as in Bevy.
        macro_rules! add {
            ($(,)?) => {};
            (($($group:tt)*) $(, $($rest:tt)*)?) => {{ add!($($group)*); add!($($($rest)*)?); }};
            ($plugin:expr $(, $($rest:tt)*)?) => {{
                app.add_plugins($plugin);
                timetable::claim(app, &timetable::row_name(stringify!($plugin)));
                add!($($($rest)*)?);
            }};
        }
        add!((
            oc_sky::plugin::SkyPlugin,
            oc_traffic::plugin::TrafficPlugin,
            oc_vehicles::plugin::VehiclesPlugin,
            oc_people::plugin::PeoplePlugin,
            oc_chat::plugin::ChatPlugin,
            oc_tally::plugin::TallyPlugin,
            oc_police::plugin::PolicePlugin,
            oc_combat::plugin::CombatPlugin,
            oc_economy::plugin::EconomyPlugin { saves: self.saves.clone() },
            oc_missions::plugin::MissionsPlugin,
            (oc_hideouts::plugin::HideoutsPlugin, oc_army::plugin::ArmyPlugin, oc_transit::plugin::TransitPlugin),
            oc_rescue::plugin::RescuePlugin,
            oc_camera::plugin::CameraPlugin,
            oc_encounters::plugin::EncountersPlugin,
            oc_animals::plugin::AnimalsPlugin,
            oc_finds::plugin::FindsPlugin,
            oc_wardrobe::plugin::WardrobePlugin,
            oc_water::plugin::WaterPlugin { assets: self.assets.clone() },
            oc_wilds::plugin::WildsPlugin,
            oc_figures::plugin::FiguresPlugin,
            oc_air::plugin::AirPlugin { assets: self.assets.clone() },
            oc_sound::plugin::SoundPlugin,
            oc_hud::plugin::HudPlugin,
            JoinPlugin { saves: self.saves.clone().unwrap_or_else(Store::usual) },
        ));
        add!((oc_birds::plugin::BirdsPlugin,));
        add!(oc_bodywork::plugin::BodyworkPlugin);
        add!(crate::inspect::InspectPlugin);
        // The hacking is switched on by `OPENCITY_EARLY=1` until it has been looked at; until then the robbery reads its default state.
        hacking(app, early());
        add!(oc_workshop::plugin::WorkshopPlugin);
        add!(oc_theft::plugin::TheftPlugin);
        add!(oc_leisure::plugin::LeisurePlugin);
        add!(oc_citylife::plugin::CitylifePlugin);
        add!(oc_horses::plugin::HorsesPlugin);
        add!(oc_gators::plugin::GatorsPlugin);
        add!(oc_farm::plugin::FarmPlugin);
        add!(oc_scenes::plugin::ScenesPlugin);
        add!(oc_wildlife::plugin::WildlifePlugin);
        add!(oc_hunting::plugin::HuntingPlugin);
        add!(oc_sealife::plugin::SealifePlugin);
        add!(oc_zoo::plugin::ZooPlugin);
        add!(oc_errands::plugin::ErrandsPlugin);
        add!(oc_cycling::plugin::CyclingPlugin);
        add!(oc_fuel::plugin::FuelPlugin);
        add!(oc_cash::plugin::CashPlugin);
        if early() {
            add!(oc_laundry::plugin::LaundryPlugin);
        } else {
            // Others write and read these whether the laundry is there or not.
            app.add_message::<oc_contract::Dirty>().add_message::<oc_contract::Heat>().add_message::<oc_contract::BagAction>();
        }
        add!(oc_rewatch::plugin::RewatchPlugin);
        // Playing together comes last, so that it changes nothing in the order of the others.
        add!(crate::net::NetPlugin);
    }
}

/// The hacking, when `on`: its plugin, its glue and its jobs. Off, nothing of it is on the phone; only its saved kit is kept.
pub fn hacking(app: &mut App, on: bool) {
    if on {
        app.add_plugins(oc_hacking::plugin::HackingPlugin);
        timetable::claim(app, &timetable::row_name(stringify!(oc_hacking::plugin::HackingPlugin)));
        app.add_plugins(crate::hacking::HackingGlue);
        timetable::claim(app, &timetable::row_name(stringify!(crate::hacking::HackingGlue)));
        app.insert_resource(oc_missions::plugin::HackingJobs);
    } else {
        app.init_resource::<oc_hacking::plugin::Hacks>();
    }
}

#[cfg(test)]
mod tests {
    use super::hacking;
    use bevy::{ecs::message::Messages, prelude::*};

    /// With the hacking off, its app does not open and it sends nothing: no app is on the phone. (`early` is always on in tests, so
    /// this calls the gate with `false` itself.)
    #[test]
    fn with_the_hacking_off_no_hacking_app_is_on_the_phone() {
        let mut app = App::new();
        hacking(&mut app, false);
        assert!(app.world().get_resource::<Messages<oc_hacking::plugin::Open>>().is_none(), "the app cannot be opened");
        assert!(app.world().get_resource::<Messages<oc_hacking::plugin::Summon>>().is_none(), "nothing is sent by it");
        assert!(app.world().get_resource::<oc_missions::plugin::HackingJobs>().is_none(), "no job is given");
    }

    #[test]
    fn with_the_hacking_on_its_app_and_its_jobs_are_there() {
        let mut app = App::new();
        hacking(&mut app, true);
        assert!(app.world().get_resource::<Messages<oc_hacking::plugin::Open>>().is_some());
        assert!(app.world().get_resource::<oc_missions::plugin::HackingJobs>().is_some());
    }
}
