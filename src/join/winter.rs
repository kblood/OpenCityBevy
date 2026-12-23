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
fn season(settings: Option<Res<Settings>>, now: Option<Res<Season>>, mut commands: Commands) {
    let Some(settings) = settings else { return };
    let season = [Season::Mild, Season::Rare, Season::Winter][settings.snow.min(2)];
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
}
