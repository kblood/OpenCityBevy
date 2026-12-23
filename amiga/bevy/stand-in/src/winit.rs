use real::prelude::*;

/// Would open the window and collect the keys. On an Amiga the back end does that, with a screen of its own.
#[derive(Default)]
pub struct WinitPlugin;
impl Plugin for WinitPlugin {
    fn build(&self, _: &mut App) {}
}

/// Always empty.
#[derive(Default)]
pub struct WinitWindows;
impl WinitWindows {
    pub fn get_window(&self, _: Entity) -> Option<&winit::window::Window> {
        None
    }
}
std::thread_local! {
    pub static WINIT_WINDOWS: std::cell::RefCell<WinitWindows> = const { std::cell::RefCell::new(WinitWindows) };
}
