//! Who plays together: players whose surroundings overlap form one group, through others too, and one of them is its master (see
//! `docs/COOP.md`). Only the host works this out, so that all machines agree.

use bevy::prelude::*;

/// Two players nearer than this, on the ground, are together.
pub const JOIN: f32 = 220.0;
/// Two who are already in one group stay so up to this far apart, so that nobody flickers in and out at the border.
pub const LEAVE: f32 = 280.0;

/// The master's number for each of the players `at` those places, in their order: the host's if it is in the group, else the
/// lowest. `before` is what came out last time, as (player, master). One who has not yet said where they are (at the origin)
/// is with nobody.
pub fn groups(at: &[(u8, Vec3)], before: &[(u8, u8)]) -> Vec<u8> {
    let was = |n: u8| before.iter().find(|b| b.0 == n).map(|b| b.1);
    let mut master: Vec<u8> = at.iter().map(|p| p.0).collect();
    let together = |a: &(u8, Vec3), b: &(u8, Vec3)| {
        let apart = Vec2::new(a.1.x - b.1.x, a.1.z - b.1.z).length();
        let stays = was(a.0).is_some() && was(a.0) == was(b.0);
        a.1 != Vec3::ZERO && b.1 != Vec3::ZERO && apart < if stays { LEAVE } else { JOIN }
    };
    // Four players at most: passing the lowest number along until nothing changes is all the search there is to do.
    for _ in 0..at.len() {
        for i in 0..at.len() {
            for j in 0..at.len() {
                if together(&at[i], &at[j]) {
                    master[i] = master[i].min(master[j]);
                }
            }
        }
    }
    master
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(x: &[f32]) -> Vec<(u8, Vec3)> {
        x.iter().enumerate().map(|(n, &x)| (n as u8, Vec3::new(x, 0.0, 5.0))).collect()
    }

    #[test]
    fn near_ones_share_a_master_through_others_too() {
        assert_eq!(groups(&places(&[0.0, 100.0]), &[]), [0, 0]);
        assert_eq!(groups(&places(&[0.0, 1000.0, 1200.0, 1400.0]), &[]), [0, 1, 1, 1]);
        assert_eq!(groups(&places(&[0.0, 400.0, 200.0]), &[]), [0, 0, 0], "a chain through the third");
        assert_eq!(groups(&places(&[0.0, JOIN + 1.0]), &[]), [0, 1]);
        assert_eq!(groups(&[(0, Vec3::ZERO), (1, Vec3::ZERO)], &[]), [0, 1], "nowhere yet");
    }

    #[test]
    fn at_the_border_a_group_neither_forms_nor_breaks() {
        let between = places(&[1.0, 1.0 + (JOIN + LEAVE) / 2.0]);
        assert_eq!(groups(&between, &[(0, 0), (1, 1)]), [0, 1]);
        assert_eq!(groups(&between, &[(0, 0), (1, 0)]), [0, 0]);
        assert_eq!(groups(&places(&[1.0, LEAVE + 2.0]), &[(0, 0), (1, 0)]), [0, 1]);
    }
}
