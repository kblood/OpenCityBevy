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

/// The beach's share of the usual crowd for the season, every frame: 1 while the seasons are off (see `early()`).
fn season_beach(
    clock: Res<oc_contract::Clock>,
    on: Res<oc_hud::settings::SeasonsOn>,
    settings: Res<oc_hud::settings::Settings>,
    mut beach: ResMut<oc_citylife::plugin::BeachSeason>,
) {
    let shore = oc_citylife::places::Shore {
        towels: oc_sky::season::beach_share(on.0, clock.day, settings.season),
        walkers: oc_sky::season::walkers_share(on.0, clock.day, settings.season),
        plain: oc_sky::season::plain_walkers(on.0, clock.day, settings.season),
    };
    if beach.0 != shore {
        beach.0 = shore;
    }
}

/// Whether a tile's strings cannot be seen from the eye: behind it, or off to one side past what the picture shows (about 40 degrees
/// either way), with the tile's own radius allowed for.
fn unseen(centre: Vec3, radius: f32, eye: Vec3, forward: Vec3) -> bool {
    let d = centre - eye;
    let along = d.dot(forward);
    let side = (d - forward * along).length();
    along < -radius || side > along.max(0.0) * 0.9 + radius
}

/// The Christmas strings, every frame. They go up and come down on the last winter days, but only where nobody can see them: a string in
/// view keeps what it has until it is out of view. The bulbs are lit from sunset to sunrise on those days, as the street lamps are.
fn christmas_lights(
    clock: Res<oc_contract::Clock>,
    on: Res<oc_hud::settings::SeasonsOn>,
    settings: Res<oc_hud::settings::Settings>,
    eyes: Query<&GlobalTransform, With<crate::stage::SceneCamera>>,
    mut strung: Query<(&crate::join::shapes::Christmas, &mut Visibility), Without<crate::join::shapes::ChristmasLit>>,
    mut lit: Query<&mut Visibility, With<crate::join::shapes::ChristmasLit>>,
) {
    let (day, hour, lock) = (clock.day, clock.hour, settings.season);
    let hung = oc_sky::season::christmas_hung(on.0, day, lock);
    let shown = if hung { Visibility::Visible } else { Visibility::Hidden };
    // The view of the game: the scene camera, which draws the town into the picture the window shows.
    let eye = eyes.iter().next().map(|at| (at.translation(), at.forward().as_vec3()));
    let mut flipped = 0;
    for (christmas, mut visibility) in &mut strung {
        if *visibility != shown && eye.is_some_and(|(at, forward)| unseen(christmas.centre, christmas.radius, at, forward)) {
            *visibility = shown;
            flipped += 1;
        }
    }
    if flipped > 0 {
        debug!("christmas strings: {flipped} chunks {}", if hung { "up" } else { "down" });
    }
    let lights = if oc_sky::season::christmas(on.0, day, hour, lock) { Visibility::Visible } else { Visibility::Hidden };
    for mut visibility in &mut lit {
        if *visibility != lights {
            *visibility = lights;
        }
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
            .insert_resource(oc_citylife::plugin::BeachSeason::default())
            .add_systems(Update, (season_lock, season_swell, season_beach, christmas_lights, picture_start));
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
