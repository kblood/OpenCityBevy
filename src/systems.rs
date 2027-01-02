//! The systems that make the city live, in the order their plugins are added, and what joins them. The order inside a frame comes
//! from [`Phase`](oc_contract::Phase), not from here.

use crate::{join::JoinPlugin, lives::LivesPlugin, timetable};
use bevy::camera::primitives::{Aabb, Frustum};
use bevy::prelude::*;
use oc_economy::save::Store;
use std::path::PathBuf;

/// The sea's swell for the season, every frame: 1 while the seasons are off (see `SeasonsOn`).
fn season_swell(ease: Option<Res<oc_sky::plugin::SeasonEase>>, mut swell: ResMut<oc_water::plugin::SeaSwell>) {
    let value = ease.map_or(1.0, |e| e.0.shown().swell);
    if swell.0 != value {
        swell.0 = value;
    }
}

/// The host's choices, if this machine is a guest playing with them (see `oc_net::protocol::played_by`).
pub fn played(
    side: Option<Res<oc_net::seam::Side>>,
    host: Option<Res<oc_net::protocol::HostChoices>>,
) -> Option<oc_net::protocol::Choices> {
    oc_net::protocol::played_by(*side?, *host?)
}

/// The beach's share of the usual crowd for the season, every frame: 1 while the seasons are off (see `SeasonsOn`).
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

/// Whether one string's box is in the picture. A box the frustum's planes all cut counts as in it. A box the eye stands inside always
/// does, so then its corners and centre are asked instead: it is in the picture only when one of them is in the frustum.
fn in_picture(frustum: &Frustum, bounds: &Aabb, eye: Vec3) -> bool {
    if !frustum.intersects_obb_identity(bounds) {
        return false;
    }
    let (low, high): (Vec3, Vec3) = (bounds.min().into(), bounds.max().into());
    if !(eye.cmpge(low).all() && eye.cmple(high).all()) {
        return true;
    }
    let centre = (low + high) / 2.0;
    let corners = [
        low,
        high,
        Vec3::new(low.x, low.y, high.z),
        Vec3::new(low.x, high.y, low.z),
        Vec3::new(high.x, low.y, low.z),
        Vec3::new(high.x, high.y, low.z),
        Vec3::new(low.x, high.y, high.z),
        Vec3::new(high.x, low.y, high.z),
    ];
    corners.iter().chain(std::iter::once(&centre)).any(|&p| frustum.intersects_obb_identity(&Aabb::from_min_max(p, p)))
}

/// Whether a chunk is out of view: none of its strings is in the picture. Only asked when the chunk has to change.
fn out_of_view(frustum: &Frustum, strings: &[Aabb], eye: Vec3) -> bool {
    !strings.iter().any(|bounds| in_picture(frustum, bounds, eye))
}

/// The distance from a point to a box (0 inside it).
fn distance_to(bounds: &Aabb, point: Vec3) -> f32 {
    let (centre, half): (Vec3, Vec3) = (bounds.center.into(), bounds.half_extents.into());
    ((point - centre).abs() - half).max(Vec3::ZERO).length()
}

/// What the plays read of the Christmas strings, every frame: the chunk with the string nearest the eye, how far that string is, and whether
/// it is hung and lit.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct ChristmasCount {
    pub near_chunk: Option<Entity>,
    pub near_distance: f32,
    pub near_hung: bool,
    pub near_lit: bool,
}

/// The Christmas strings, every frame. They go up and come down on the last winter days, but only where nobody can see them: a chunk in
/// the picture keeps what it has, and a chunk is only looked at when it has to change. Everything goes straight to the calendar when nobody
/// can see the town: on the first frame, when the camera jumps (a teleport, a bed, a load) and when the strings were just made.
fn christmas_lights(
    clock: Res<oc_contract::Clock>,
    on: Res<oc_hud::settings::SeasonsOn>,
    settings: Res<oc_hud::settings::Settings>,
    eyes: Query<(&GlobalTransform, &Frustum), With<crate::stage::SceneCamera>>,
    made: Query<(), Added<crate::join::shapes::Christmas>>,
    mut count: ResMut<ChristmasCount>,
    mut last: Local<Option<Vec3>>,
    people: Query<&oc_contract::Body>,
    mut strung: Query<
        (Entity, &crate::join::shapes::Christmas, &mut Visibility, Has<crate::join::shapes::TreeSolids>),
        Without<crate::join::shapes::ChristmasLit>,
    >,
) {
    let hung = oc_sky::season::christmas_hung(on.0, clock.day, settings.season);
    let folk: Vec<Vec2> = people.iter().map(|b| Vec2::new(b.at.x, b.at.z)).collect();
    let shown = if hung { Visibility::Visible } else { Visibility::Hidden };
    // The view of the game: the scene camera, which draws the town into the picture the window shows.
    let view = eyes.iter().next().map(|(at, frustum)| (at.translation(), frustum));
    let jumped = match (view, *last) {
        (Some((at, _)), Some(was)) => at.distance(was) > 40.0,
        _ => true,
    };
    *last = view.map(|(at, _)| at);
    let snap = jumped || !made.is_empty();
    let mut near = (f32::MAX, None, false);
    for (entity, christmas, mut visibility, is_tree) in &mut strung {
        if *visibility != shown {
            let unseen = match view {
                Some((at, frustum)) => out_of_view(frustum, &christmas.strings, at),
                None => true,
            };
            // A tree does not go up while a person or a car stands within 3 m of it: it waits, and is tried again every frame.
            let waits = is_tree
                && shown == Visibility::Visible
                && christmas.strings.iter().any(|bounds| folk.iter().any(|p| crate::christmas_tree::crowded(*p, bounds)));
            if (snap || unseen) && !waits {
                *visibility = shown;
            }
        }
        if let Some((at, _)) = view {
            let d = christmas.strings.iter().map(|bounds| distance_to(bounds, at)).fold(f32::MAX, f32::min);
            if d < near.0 {
                near = (d, Some(entity), *visibility == Visibility::Visible);
            }
        }
    }
    *count = ChristmasCount { near_chunk: near.1, near_distance: near.0, near_hung: near.2, near_lit: false };
}

/// The lit bulbs of the strings, every frame: lit from sunset to sunrise on the days their chunk is hung, and never without it.
fn christmas_bulbs(
    clock: Res<oc_contract::Clock>,
    on: Res<oc_hud::settings::SeasonsOn>,
    settings: Res<oc_hud::settings::Settings>,
    chunks: Query<&Visibility, (With<crate::join::shapes::Christmas>, Without<crate::join::shapes::ChristmasLit>)>,
    mut lit: Query<(&crate::join::shapes::ChristmasLit, &mut Visibility)>,
    mut count: ResMut<ChristmasCount>,
) {
    let dark = oc_sky::season::christmas(on.0, clock.day, clock.hour, settings.season);
    for (of, mut visibility) in &mut lit {
        let up = chunks.get(of.0).is_ok_and(|v| *v == Visibility::Visible);
        let want = if dark && up { Visibility::Visible } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
        if count.near_chunk == Some(of.0) {
            count.near_lit = want == Visibility::Visible;
        }
    }
}

/// A Christmas tree is solid while it is up: its solids go into the town when its chunk is shown and out when it is hidden. The chunk
/// changes only where nobody can see it (see `christmas_lights`), so a car never meets a tree that is not there.
fn christmas_tree_solids(
    town: Option<ResMut<oc_contract::Town>>,
    game: Option<ResMut<crate::game::Game>>,
    mut trees: Query<(&Visibility, &mut crate::join::shapes::TreeSolids), Changed<Visibility>>,
) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    for (visibility, mut tree) in &mut trees {
        let up = *visibility == Visibility::Visible;
        if up == tree.up {
            continue;
        }
        tree.up = up;
        let parts = tree.parts.clone();
        crate::join::solids::edit(&mut town, &mut game, |world| {
            for (key, solid) in parts {
                if up {
                    world.put(key, solid);
                } else {
                    world.remove(key);
                }
            }
        });
    }
}

/// The choices of the host, as its settings say them: the season lock and Snow, sent to the guests with the day and the weather.
fn host_choices(settings: Res<oc_hud::settings::Settings>, choices: Option<ResMut<oc_net::protocol::Choices>>) {
    let Some(mut choices) = choices else { return };
    let now = oc_net::protocol::Choices { season: settings.season as u8, snow: settings.snow as u8 };
    if *choices != now {
        *choices = now;
    }
}

/// What the settings page shows for the season and Snow while playing together: the host's (see `HostShows`).
fn host_shows(
    side: Option<Res<oc_net::seam::Side>>,
    host: Option<Res<oc_net::protocol::HostChoices>>,
    mut shows: ResMut<oc_hud::settings::HostShows>,
) {
    let now = played(side, host).map(|c| (usize::from(c.season), usize::from(c.snow)));
    if shows.0 != now {
        shows.0 = now;
    }
}

/// The time per arrow of a sequence, copied from the settings every frame: the hacks and the safes read it.
fn key_time(settings: Res<oc_hud::settings::Settings>, mut key: ResMut<oc_contract::KeyTime>) {
    let secs = oc_hud::settings::KEY_SECS[settings.key_time.min(oc_hud::settings::KEY_SECS.len() - 1)];
    if key.0 != secs {
        key.0 = secs;
    }
}

/// The season the settings ask for, copied to the sky every frame (an index into `oc_sky::season::LOCKS`). A guest playing together
/// with the host has the host's; its own setting is left alone.
fn season_lock(
    settings: Res<oc_hud::settings::Settings>,
    side: Option<Res<oc_net::seam::Side>>,
    host: Option<Res<oc_net::protocol::HostChoices>>,
    mut seasons: ResMut<oc_sky::plugin::Seasons>,
) {
    let lock = played(side, host).map_or(settings.season, |c| usize::from(c.season));
    if seasons.lock != lock {
        seasons.lock = lock;
    }
}

/// Whether what is not ready for players yet is in the game: the building plots, the hacking and the laundry. In every debug build and test, and in a
/// release build started with `OPENCITY_EARLY=1`, as the plays of those lanes are. Take a plugin out of here when it is ready.
pub fn early() -> bool {
    cfg!(debug_assertions) || oc_platform::env::var("OPENCITY_EARLY").is_ok_and(|v| v == "1")
}

/// Put into the app before the game is, it is built as players get it, without what is not ready for them yet. For the test
/// of that: tests are debug builds, where `early` is always on.
#[derive(Resource)]
pub struct AsReleased;

/// `early` for the game being put together in `app`.
pub fn early_in(app: &App) -> bool {
    early() && !app.world().contains_resource::<AsReleased>()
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
        // The seasons are in the released game (0.5.90): on in every build. Off, the sky is the old one. Only these follow the seasons;
        // what is not ready for players (the hacking, the laundry and the building plots) follows `early_in` below.
        let seasons = true;
        app.insert_resource(oc_hud::settings::SeasonsOn(seasons))
            .init_resource::<oc_hud::settings::HostShows>()
            .insert_resource(oc_sky::plugin::Seasons { on: seasons, lock: 0 })
            .insert_resource(oc_citylife::plugin::BeachSeason::default())
            .init_resource::<ChristmasCount>()
            .init_resource::<oc_contract::KeyTime>()
            .add_systems(
                Update,
                (
                    host_choices,
                    host_shows,
                    key_time,
                    season_lock,
                    season_swell,
                    season_beach,
                    (christmas_lights, christmas_bulbs, christmas_tree_solids).chain(),
                    picture_start,
                ),
            );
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
            LivesPlugin { assets: self.assets.clone() },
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
        let early = early_in(app);
        hacking(app, early);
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
        if early {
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

    #[test]
    fn a_guest_playing_together_has_the_hosts_season_lock_and_its_own_comes_back() {
        use super::season_lock;
        use oc_net::{
            protocol::{Choices, HostChoices},
            seam::Side,
        };
        let mut app = App::new();
        app.insert_resource(oc_hud::settings::Settings { season: 2, ..Default::default() })
            .init_resource::<oc_sky::plugin::Seasons>()
            .insert_resource(Side::Guest(1))
            .insert_resource(HostChoices(Some(Choices { season: 4, snow: 0 })))
            .add_systems(Update, season_lock);
        app.update();
        assert_eq!(app.world().resource::<oc_sky::plugin::Seasons>().lock, 4);
        // The host changes its season: the guest follows at once.
        app.insert_resource(HostChoices(Some(Choices { season: 1, snow: 0 })));
        app.update();
        assert_eq!(app.world().resource::<oc_sky::plugin::Seasons>().lock, 1);
        // The guest's own setting is never written.
        assert_eq!(app.world().resource::<oc_hud::settings::Settings>().season, 2);
        // Left the game: its own choice holds again.
        app.insert_resource(Side::Alone);
        app.update();
        assert_eq!(app.world().resource::<oc_sky::plugin::Seasons>().lock, 2);
    }

    #[test]
    fn the_host_tells_its_season_and_snow_choices() {
        use super::host_choices;
        use oc_net::protocol::Choices;
        let mut app = App::new();
        app.insert_resource(oc_hud::settings::Settings { season: 3, snow: 2, ..Default::default() })
            .init_resource::<Choices>()
            .add_systems(Update, host_choices);
        app.update();
        assert_eq!(*app.world().resource::<Choices>(), Choices { season: 3, snow: 2 });
    }
}

#[cfg(test)]
mod christmas_tests {
    use super::*;
    use crate::join::shapes::{Christmas, ChristmasLit};
    use crate::stage::SceneCamera;
    use bevy::camera::{CameraProjection, PerspectiveProjection};

    /// A chunk of strings, 16 m square and 2 m high, centred on `centre`.
    fn chunk_at(centre: Vec3) -> Aabb {
        Aabb::from_min_max(centre - Vec3::new(8.0, 1.0, 8.0), centre + Vec3::new(8.0, 1.0, 8.0))
    }

    /// A camera at `at` looking along `forward`, with this vertical field of view and aspect ratio, and its frustum.
    fn eye(at: Vec3, forward: Vec3, fov_deg: f32, aspect: f32) -> (GlobalTransform, Frustum) {
        let projection = PerspectiveProjection { fov: fov_deg.to_radians(), aspect_ratio: aspect, near: 0.1, far: 300.0, ..default() };
        let transform = GlobalTransform::from(Transform::from_translation(at).looking_to(forward, Vec3::Y));
        let frustum = projection.compute_frustum(&transform);
        (transform, frustum)
    }

    /// The game's Christmas systems on a camera-less world, on `day` at `hour`, with the seasons on and the season set to automatic.
    fn world(day: u32, hour: f32) -> App {
        let mut app = App::new();
        app.insert_resource(oc_contract::Clock { seconds: 0.0, dt: 0.0, day, hour });
        app.insert_resource(oc_hud::settings::SeasonsOn(true));
        app.insert_resource(oc_hud::settings::Settings { season: 0, ..Default::default() });
        app.init_resource::<ChristmasCount>();
        app.add_systems(Update, (christmas_lights, christmas_bulbs).chain());
        app
    }

    /// A chunk of strings with its lit bulbs, both hidden. Returns the chunk's entity.
    fn chunk(app: &mut App, centre: Vec3) -> Entity {
        let entity = app.world_mut().spawn((Christmas { strings: vec![chunk_at(centre)] }, Visibility::Hidden)).id();
        app.world_mut().spawn((ChristmasLit(entity), Visibility::Hidden));
        entity
    }

    /// The scene camera, placed (or moved) at `at` looking along `forward`.
    fn look(app: &mut App, at: Vec3, forward: Vec3, fov_deg: f32, aspect: f32) {
        let (transform, frustum) = eye(at, forward, fov_deg, aspect);
        let world = app.world_mut();
        let camera = match world.query_filtered::<Entity, With<SceneCamera>>().iter(world).next() {
            Some(camera) => camera,
            None => world.spawn(SceneCamera).id(),
        };
        world.entity_mut(camera).insert((transform, frustum));
    }

    fn visible(app: &App, entity: Entity) -> bool {
        *app.world().get::<Visibility>(entity).unwrap() == Visibility::Visible
    }

    fn lit_shown(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut lit = world.query::<(&ChristmasLit, &Visibility)>();
        lit.iter(world).all(|(_, v)| *v == Visibility::Visible)
    }

    fn set(app: &mut App, entity: Entity, shown: bool) {
        *app.world_mut().get_mut::<Visibility>(entity).unwrap() = if shown { Visibility::Visible } else { Visibility::Hidden };
    }

    #[test]
    fn lit_bulbs_show_only_with_their_chunk_and_in_the_dark() {
        let mut app = world(26, 22.0);
        let chunk_entity = chunk(&mut app, Vec3::new(0.0, 5.0, 40.0));
        look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::Z, 60.0, 16.0 / 9.0);
        app.update();
        assert!(visible(&app, chunk_entity) && lit_shown(&mut app), "the first frame puts the calendar's strings up, lit at night");
        // Put the chunk down while the camera looks at it: its lit bulbs must go with it, even in the dark.
        set(&mut app, chunk_entity, false);
        app.update();
        assert!(!lit_shown(&mut app), "lit bulbs never show without their chunk");
        // Daylight: the bulbs go out, the chunk stays.
        set(&mut app, chunk_entity, true);
        app.world_mut().resource_mut::<oc_contract::Clock>().hour = 12.0;
        app.update();
        assert!(!lit_shown(&mut app) && visible(&app, chunk_entity));
    }

    #[test]
    fn a_chunk_round_the_player_goes_up_when_they_look_away() {
        let mut app = world(26, 12.0);
        let chunk_entity = chunk(&mut app, Vec3::new(0.0, 5.0, 0.0));
        // The player stands at the chunk's +X wall and looks out through it: the chunk is behind them, out of view.
        look(&mut app, Vec3::new(7.9, 1.6, 0.0), Vec3::X, 60.0, 16.0 / 9.0);
        app.update();
        assert!(visible(&app, chunk_entity), "first frame: the calendar is followed");
        set(&mut app, chunk_entity, false);
        app.update();
        assert!(visible(&app, chunk_entity), "a chunk the player stands in and looks away from goes up");
        // Looking back at it inside the chunk: it is in view and stays down.
        set(&mut app, chunk_entity, false);
        look(&mut app, Vec3::new(7.9, 1.6, 0.0), Vec3::NEG_X, 60.0, 16.0 / 9.0);
        app.update();
        assert!(!visible(&app, chunk_entity), "a chunk in view keeps what it has");
    }

    #[test]
    fn no_change_inside_the_frustum_and_a_change_outside_it() {
        for fov in [60.0_f32, 71.0] {
            for aspect in [16.0_f32 / 9.0, 21.0 / 9.0] {
                let half = ((fov / 2.0).to_radians().tan() * aspect).atan().to_degrees();
                // Inside the picture, near the edge: a chunk 40 m away, at 0.8 of the half angle, must not be moved.
                let mut app = world(26, 12.0);
                let entity =
                    chunk(&mut app, Vec3::new((0.8 * half).to_radians().sin() * 40.0, 5.0, (0.8 * half).to_radians().cos() * 40.0));
                look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::Z, fov, aspect);
                app.update();
                set(&mut app, entity, false);
                app.update();
                assert!(!visible(&app, entity), "fov {fov} aspect {aspect}: a chunk in the picture is not moved");
                // Well outside the edge: the same distance, 25 degrees past the half angle, goes up.
                let mut app = world(26, 12.0);
                let angle = (half + 25.0).to_radians();
                let entity = chunk(&mut app, Vec3::new(angle.sin() * 40.0, 5.0, angle.cos() * 40.0));
                look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::Z, fov, aspect);
                app.update();
                set(&mut app, entity, false);
                app.update();
                assert!(visible(&app, entity), "fov {fov} aspect {aspect}: a chunk out of the picture goes up");
            }
        }
    }

    #[test]
    fn a_string_in_the_middle_of_its_box_goes_up_when_the_player_looks_across_it() {
        // A thin string box, four metres long along X, with the eye in its middle: looking along it, the picture shows it; looking
        // across it, its corners are all out of the picture, and the chunk goes up.
        let string = Aabb::from_min_max(Vec3::new(-4.0, 1.5, -0.5), Vec3::new(4.0, 1.7, 0.5));
        let mut app = world(26, 12.0);
        let entity = app.world_mut().spawn((Christmas { strings: vec![string] }, Visibility::Hidden)).id();
        look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::X, 60.0, 16.0 / 9.0);
        app.update();
        assert!(visible(&app, entity), "first frame: the calendar is followed");
        set(&mut app, entity, false);
        look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::X, 60.0, 16.0 / 9.0);
        app.update();
        assert!(!visible(&app, entity), "looking along the string in the middle: it is in view and stays down");
        look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::Z, 60.0, 16.0 / 9.0);
        app.update();
        assert!(visible(&app, entity), "looking across the string in the middle: it goes up");
    }

    #[test]
    fn everything_goes_straight_to_the_calendar_on_the_first_frame() {
        // A load on day 26 with the camera facing away from the street: the strings are up at once.
        let mut app = world(26, 12.0);
        let entity = chunk(&mut app, Vec3::new(0.0, 5.0, 40.0));
        look(&mut app, Vec3::new(0.0, 1.6, 0.0), Vec3::NEG_Z, 60.0, 16.0 / 9.0);
        app.update();
        assert!(visible(&app, entity));
        // Off the calendar days they come down as soon as the camera jumps, even though the street is in view.
        app.world_mut().resource_mut::<oc_contract::Clock>().day = 10;
        look(&mut app, Vec3::new(0.0, 1.6, -100.0), Vec3::Z, 60.0, 16.0 / 9.0);
        app.update();
        assert!(!visible(&app, entity), "after a jump, the strings follow the calendar");
    }
}
