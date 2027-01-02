//! Tells the sky how much winter there is: "Snow" on the settings page.

use crate::core::Between;
use bevy::prelude::*;
use oc_hud::wants::Settings;
use oc_sky::wants::Season;

pub struct WinterJoin;
impl Plugin for WinterJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, season.in_set(Between::Begin));
    }
}

/// The sky leaves a day of snow from a save alone until somebody has told it the season, so there is none before the settings.
fn season(
    settings: Option<Res<Settings>>,
    side: Option<Res<oc_net::seam::Side>>,
    host: Option<Res<oc_net::protocol::HostChoices>>,
    now: Option<Res<Season>>,
    mut commands: Commands,
) {
    let Some(settings) = settings else { return };
    // A guest playing together with the host has the host's Snow setting, as the snow lies on the ground both walk on.
    let snow = crate::systems::played(side, host).map_or(settings.snow, |c| usize::from(c.snow));
    let season = [Season::Mild, Season::Rare, Season::Winter][snow.min(2)];
    if now.is_none_or(|now| *now != season) {
        commands.insert_resource(season);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_says_how_much_winter_there_is() {
        let mut app = App::new();
        app.add_plugins(WinterJoin);
        app.update();
        assert!(!app.world().contains_resource::<Season>(), "nobody has said anything");
        app.init_resource::<Settings>().update();
        assert_eq!(*app.world().resource::<Season>(), Season::Rare);
        for (snow, season) in [(0, Season::Mild), (2, Season::Winter), (9, Season::Winter), (1, Season::Rare)] {
            app.world_mut().resource_mut::<Settings>().snow = snow;
            app.update();
            assert_eq!(*app.world().resource::<Season>(), season);
        }
    }

    #[test]
    fn a_guest_playing_together_has_the_hosts_snow_and_its_own_comes_back() {
        use oc_net::{
            protocol::{Choices, HostChoices},
            seam::Side,
        };
        let mut app = App::new();
        app.add_plugins(WinterJoin).insert_resource(Settings { snow: 0, ..Default::default() });
        app.insert_resource(Side::Guest(1)).insert_resource(HostChoices(Some(Choices { season: 0, snow: 2 })));
        app.update();
        assert_eq!(*app.world().resource::<Season>(), Season::Winter);
        assert_eq!(app.world().resource::<Settings>().snow, 0, "the guest's own setting is not written");
        app.insert_resource(Side::Alone);
        app.update();
        assert_eq!(*app.world().resource::<Season>(), Season::Mild);
    }
}
