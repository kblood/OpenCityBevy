//! The icon of the window and of its button in the taskbar. On Windows it is the one linked into the program (see `build.rs`).

use bevy::{ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow, winit::WINIT_WINDOWS};
use winit::window::{Icon, Window as Pane};

pub struct FacePlugin;
impl Plugin for FacePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, show);
    }
}

/// Once, as soon as the window is there. A window without an icon is no reason to stop.
fn show(_here: NonSendMarker, windows: Query<Entity, With<PrimaryWindow>>, mut done: Local<bool>) {
    let (false, Ok(entity)) = (*done, windows.single()) else { return };
    WINIT_WINDOWS.with_borrow(|all| {
        let Some(window) = all.get_window(entity) else { return };
        *done = true;
        give(window);
    });
}

#[cfg(windows)]
fn give(window: &Pane) {
    use winit::{
        dpi::PhysicalSize,
        platform::windows::{IconExtWindows, WindowExtWindows},
    };
    // The one of the right size, so that Windows does not have to shrink a bigger one.
    let icon = |size: f64| {
        let size = (size * window.scale_factor()).round() as u32;
        Icon::from_resource(1, Some(PhysicalSize::new(size, size))).ok()
    };
    window.set_window_icon(icon(16.0));
    window.set_taskbar_icon(icon(32.0));
}

#[cfg(not(windows))]
fn give(window: &Pane) {
    window.set_window_icon(picture().and_then(|(dots, wide, high)| Icon::from_rgba(dots, wide, high).ok()));
}

/// Red, green, blue and alpha of each dot, and the size.
#[cfg(any(test, not(windows)))]
fn picture() -> Option<(Vec<u8>, u32, u32)> {
    let file = std::io::Cursor::new(include_bytes!("../art/icon/opencity-256.png"));
    let mut reader = png::Decoder::new(file).read_info().ok()?;
    let mut dots = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut dots).ok()?;
    (info.color_type == png::ColorType::Rgba).then_some((dots, info.width, info.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_of_the_window_can_be_an_icon() {
        let (dots, wide, high) = picture().expect("a picture with alpha");
        assert_eq!((wide, high), (256, 256));
        assert_eq!(dots[3], 0, "the corners are round");
        assert_eq!(dots[(128 * 256 + 128) * 4 + 3], 255);
        assert!(Icon::from_rgba(dots, wide, high).is_ok());
    }

    #[test]
    fn the_resource_holds_every_size_of_the_icon_file() {
        let (ico, res) = (include_bytes!("../art/icon/opencity.ico"), include_bytes!("../art/icon/icon.res"));
        let long = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let short = |b: &[u8], at: usize| u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize;
        // Kind, number and data of each entry of the resource; each begins at a multiple of four.
        let (mut entries, mut at) = (Vec::new(), 0);
        while at < res.len() {
            let (size, head) = (long(res, at), long(res, at + 4));
            entries.push((short(res, at + 10), short(res, at + 14), &res[at + head..at + head + size]));
            at = (at + head + size).next_multiple_of(4);
        }
        let (_, _, list) = entries.iter().find(|e| (e.0, e.1) == (14, 1)).expect("an icon with the number 1");
        let count = short(ico, 4);
        assert_eq!(short(list, 4), count);
        let mut sizes = Vec::new();
        for i in 0..count {
            let (a, b) = (&ico[6 + 16 * i..][..16], &list[6 + 14 * i..][..14]);
            assert_eq!(a[..12], b[..12], "size, colours and length of picture {i}");
            let data = &ico[long(a, 12)..][..long(a, 8)];
            assert!(entries.iter().any(|e| (e.0, e.1) == (3, short(b, 12)) && e.2 == data), "picture {i}");
            sizes.push(a[0]);
        }
        // 0 stands for 256.
        assert_eq!(sizes, [16, 20, 24, 32, 40, 48, 64, 128, 0]);
    }
}
