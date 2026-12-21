//! The systems that make the city live, in the order their plugins are added. The order inside a frame comes from
//! [`Phase`](oc_contract::Phase), not from here.

use bevy::prelude::*;

pub struct SystemsPlugin;

impl Plugin for SystemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            oc_sky::plugin::SkyPlugin,
            oc_traffic::plugin::TrafficPlugin,
            oc_vehicles::plugin::VehiclesPlugin,
            oc_people::plugin::PeoplePlugin,
            oc_police::plugin::PolicePlugin,
            oc_combat::plugin::CombatPlugin,
            oc_economy::plugin::EconomyPlugin,
            oc_missions::plugin::MissionsPlugin,
            oc_figures::plugin::FiguresPlugin,
            oc_sound::plugin::SoundPlugin,
            oc_hud::plugin::HudPlugin,
        ));
    }
}
