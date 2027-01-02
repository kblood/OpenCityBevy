//! The far part of the street: from where the near ring ends to where nobody can tell that somebody comes or goes. It is thinly
//! peopled, and whoever is there is one of the crowd like any other, so that coming nearer changes nothing that can be seen.

use super::{Birth, GONE, Population, RING};
use crate::{crowd::Crowd, mind::Scene, streets::Streets};

/// So far off nobody can tell. Nearer than this, whoever appears or goes is out of the picture or behind something.
pub const SEEN: f32 = 200.0;
/// People go when they are farther than this.
pub(crate) const OUT: f32 = 215.0;
/// People far off for each one of the usual number near by.
const SHARE: f32 = 0.6;

/// How many of `usual` near people there are beyond [`GONE`].
pub(super) fn wanted(usual: usize) -> usize {
    (usual as f32 * SHARE).round() as usize
}

impl Population {
    /// Newcomers for the far band, where `have` of them are now and `want` are to be.
    pub(super) fn fill_afar(
        &mut self,
        (want, have): (usize, usize),
        (crowd, s, streets, eye): (&Crowd, &Scene, &Streets, &super::Eye),
        filling: bool,
        births: &mut Vec<Birth>,
    ) {
        let short = want.saturating_sub(have).min(if filling { 14 } else { 4 });
        std::mem::swap(&mut self.around, &mut self.afar);
        self.band = (GONE, SEEN);
        for _ in 0..short {
            births.extend(self.place(crowd, s, streets, eye, filling, births));
        }
        std::mem::swap(&mut self.around, &mut self.afar);
        self.band = RING;
    }
}
