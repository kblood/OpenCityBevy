//! Work in pieces between the frames. There is one thread, and the browser calls the page dead if it stands still for long.

use oc_platform::{
    page,
    time::{Duration, Instant},
};
use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
};

type Piece = (&'static str, Box<dyn FnOnce() + Send>);
static PIECES: Mutex<VecDeque<Piece>> = Mutex::new(VecDeque::new());

/// So long the pieces may keep a frame from its work. A single one can take longer.
const SHARE: Duration = Duration::from_millis(60);
/// While nothing is drawn; the page only moves its bar in between.
const UNSEEN: Duration = Duration::from_millis(200);

/// To be done after all that waits already.
pub fn later(name: &'static str, work: impl FnOnce() + Send + 'static) {
    PIECES.lock().unwrap_or_else(PoisonError::into_inner).push_back((name, Box::new(work)));
}

pub fn go_on() {
    let (begun, share) = (Instant::now(), if page::building() { UNSEEN } else { SHARE });
    while begun.elapsed() < share {
        // A piece may add others, so the list is free while it runs.
        let next = PIECES.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
        let Some((name, work)) = next else { return };
        let before = Instant::now();
        work();
        let took = before.elapsed();
        if took > SHARE {
            bevy::log::info!("{name} took {} ms", took.as_millis());
        }
    }
}
