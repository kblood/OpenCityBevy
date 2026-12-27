//! Tells everybody who fills the city how full it may be, from the settings: as the quality says, or as the player or the automatic
//! quality wants it.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::Plenty;
use oc_hud::wants::Settings;

pub struct PlentyJoin;
impl Plugin for PlentyJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plenty>().add_systems(Update, level.in_set(Between::Begin));
    }
}

fn level(settings: Option<Res<Settings>>, mut plenty: ResMut<Plenty>) {
    if let Some(settings) = settings {
        plenty.set_if_neq(Plenty(settings.fullness() as u8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quality_says_how_full_the_city_is() {
        let mut app = App::new();
        app.add_plugins(PlentyJoin);
        // Without settings it is as full as usual.
        app.update();
        assert_eq!(*app.world().resource::<Plenty>(), Plenty(1));
        app.init_resource::<Settings>();
        for (quality, plenty) in [(0, 0), (2, 2), (1, 1), (9, 2)] {
            app.world_mut().resource_mut::<Settings>().quality = quality;
            app.update();
            assert_eq!(*app.world().resource::<Plenty>(), Plenty(plenty));
        }
        // The player's word comes first; the game's own counts only where both are left to it.
        for (streets, auto, thin, plenty) in
            [(1, true, true, 2), (2, false, false, 0), (0, true, true, 0), (0, false, true, 1), (0, true, false, 1)]
        {
            app.insert_resource(Settings { quality: 1, auto, streets, thin, ..default() });
            app.update();
            assert_eq!(*app.world().resource::<Plenty>(), Plenty(plenty), "{streets} {auto} {thin}");
        }
        assert_eq!([0, 1, 2, 9].map(|l| Plenty(l).of([5, 6, 7])), [5, 6, 7, 7]);
    }
}
