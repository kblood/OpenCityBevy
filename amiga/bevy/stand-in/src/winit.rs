use real::prelude::*;

/// Would open the window and collect the keys. On an Amiga the back end does that, with a screen of its own.
#[derive(Default)]
pub struct WinitPlugin;
impl Plugin for WinitPlugin {
    fn build(&self, _: &mut App) {}
}
