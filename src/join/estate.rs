//! How the story ended, told to those whose life it changes. The missions know it, the economy and the tower's guards ask.

use bevy::prelude::*;
use oc_contract::{Clock, Restored};
use oc_economy::{estate::End, wants::StoryEnd as Told};
use oc_hideouts::wants::SetTruce;
use oc_missions::wants::StoryEnd;

/// The hideout on top of the player's own building.
const TOWER: &str = "sawgrass-tower";

pub fn story_end(
    clock: Res<Clock>,
    end: Res<StoryEnd>,
    mut told: ResMut<Told>,
    mut restored: MessageReader<Restored>,
    // Seconds until the guards are told, and the day on which they were.
    mut guards: Local<(f32, Option<u32>)>,
    mut truce: MessageWriter<SetTruce>,
) {
    told.set_if_neq(Told(match *end {
        StoryEnd::Open => End::Open,
        StoryEnd::Burnt => End::Burnt,
        StoryEnd::Signed => End::Signed,
    }));
    let (wait, day) = &mut *guards;
    if restored.read().count() > 0 || *end != StoryEnd::Signed {
        // After loading, the hideouts forget first.
        (*wait, *day) = (1.0, None);
        return;
    }
    // Whoever owns the building is a guest again on the next day, whatever happened.
    *wait -= clock.dt;
    if *wait <= 0.0 && *day != Some(clock.day) {
        *day = Some(clock.day);
        truce.write(SetTruce { hideout: TOWER.into(), on: true });
    }
}

#[cfg(test)]
mod tests {
    use oc_combat::weapons::find;
    use oc_economy::{
        goods::{Gives, sold_at},
        shops::Kind,
    };

    /// The shop asks how much there is room for by these names.
    #[test]
    fn the_gun_shop_sells_what_can_be_carried() {
        for goods in sold_at(Kind::Guns).iter().chain(sold_at(Kind::Pawn)) {
            if let Gives::Weapon(id, _) | Gives::Rounds(id, _) = goods.gives {
                assert!(find(id).is_some(), "{id}");
            }
        }
    }
}
