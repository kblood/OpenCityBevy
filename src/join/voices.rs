//! People are heard as they look: what the figures know of somebody goes to the sound, once.

use bevy::prelude::*;
use oc_contract::Phase;
use oc_figures::{looks::Looks, plugin::Drawn};
use oc_sound::wants::Speaks;

pub struct VoicesJoin;
impl Plugin for VoicesJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, looks.in_set(Phase::React));
    }
}

fn looks(mut commands: Commands, new: Query<(Entity, &Drawn), Without<Speaks>>) {
    for (who, drawn) in &new {
        commands.entity(who).try_insert(speaks(drawn.looks()));
    }
}

fn speaks(looks: &Looks) -> Speaks {
    // The back begins to bend at 62.
    Speaks { woman: looks.woman, old: looks.stoop > 0.0, build: looks.build, size: looks.size }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_figures::looks::Kind;
    use oc_sound::voices::voice_of;

    #[test]
    fn everybody_has_the_voice_of_their_looks() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..600 {
            let l = Looks::new(Kind::Civilian, seed);
            let (voice, _) = voice_of(speaks(&l), seed, false);
            assert_eq!((voice.woman, voice.age > 0.65), (l.woman, l.stoop > 0.0), "{seed}");
            seen.insert(voice.id);
        }
        assert_eq!(seen.len(), 9, "{seen:?}");
    }
}
