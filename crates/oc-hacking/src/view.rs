//! The picture of a camera being watched: one extra camera that renders the camera's place into a small image, and a sprite that lays
//! the image over the window, bottom right. Both exist only while a camera is watched; nothing renders otherwise. The picture is
//! refreshed `FPS` times a second, by switching the camera on for one frame at a time.

use crate::plugin::Hacks;
use bevy::{
    camera::RenderTarget,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    prelude::*,
    render::render_resource::TextureFormat,
};
use oc_contract::Clock;

/// The picture's size in pixels, before it is scaled up on the window.
pub const SIZE: UVec2 = UVec2::new(320, 180);
/// Pictures a second.
pub const FPS: f32 = 12.0;
/// Radians the camera looks down, so the floor of a room shows.
const DOWN: f32 = 0.2;
/// Window pixels from the window's edges to the picture.
const MARGIN: f32 = 24.0;
/// The sprite is drawn above the head-up display.
const Z: f32 = 6.0;
/// Metres from the lens within which nothing is drawn: the camera's own mount and its status lamp, which hang at the lens.
pub const NEAR: f32 = 0.6;

/// The camera that renders the picture. It is not active between two pictures.
#[derive(Component)]
pub struct WatchCamera;

/// The sprite that shows the picture on the window.
#[derive(Component)]
pub struct WatchPicture;

/// The picture's image while it exists, and the seconds until the next picture is taken.
#[derive(Resource, Default)]
pub struct WatchView {
    pub image: Option<Handle<Image>>,
    pub wait: f32,
    /// What the view is looking at, by camera id, so a new camera is pointed at once.
    pub of: Option<u32>,
}

/// The output the picture is laid on, in pixels: the window, or the picture a play draws. The root crate keeps it up to date.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Screen(pub UVec2);

impl Default for Screen {
    fn default() -> Self {
        Screen(UVec2::new(1920, 1080))
    }
}

/// The sprite's size and its centre, on an output of `screen` pixels, in the bottom right corner. The picture is the full size on a
/// screen of 1080 lines or more, and half of it below that: a power of two, so the pixels stay whole. The menu sits in the middle
/// half of the screen, so the picture's strip on the right is a quarter of the width, and the picture fits in it.
/// The same convention as the stage's own pictures: the centre of the output is the origin.
pub fn layout(screen: UVec2) -> (Vec2, Vec3) {
    let size = screen.as_vec2();
    let scale = if screen.y >= 1080 { 1.0 } else { 0.5 };
    let shown = SIZE.as_vec2() * scale;
    let at = Vec3::new(size.x / 2.0 - shown.x / 2.0 - MARGIN, -size.y / 2.0 + shown.y / 2.0 + MARGIN, Z);
    (shown, at)
}

/// Keeps the watched camera's view up to date, and removes it when nothing is watched.
pub fn watch_view(
    mut commands: Commands,
    hacks: Res<Hacks>,
    clock: Res<Clock>,
    mut view: ResMut<WatchView>,
    screen: Res<Screen>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<(Entity, &mut Transform, &mut bevy::camera::Camera), With<WatchCamera>>,
    mut sprites: Query<(Entity, &mut Sprite, &mut Transform), (With<WatchPicture>, Without<WatchCamera>)>,
) {
    let watched = hacks.watching.and_then(|(i, _)| hacks.cameras.get(i));
    let Some(camera) = watched else {
        for (e, ..) in cameras.iter() {
            commands.entity(e).despawn();
        }
        for (e, ..) in sprites.iter() {
            commands.entity(e).despawn();
        }
        if let Some(image) = view.image.take() {
            images.remove(&image);
        }
        view.of = None;
        return;
    };
    if view.image.is_none() {
        let image = images.add(picture(SIZE));
        view.image = Some(image.clone());
        view.wait = 0.0;
        let sprite = Sprite { image: image.clone(), custom_size: Some(Vec2::ZERO), ..default() };
        commands.spawn((sprite, Transform::from_xyz(0.0, 0.0, Z), WatchPicture));
        commands.spawn((
            Camera3d::default(),
            bevy::camera::Camera { order: -2, is_active: false, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
            RenderTarget::Image(image.clone().into()),
            Projection::Perspective(PerspectiveProjection { fov: 62f32.to_radians(), near: NEAR, far: 4000.0, ..default() }),
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            Transform::default(),
            WatchCamera,
        ));
    }
    let Some(image) = view.image.clone() else { return };

    // Where the view looks and where it hangs, whenever the camera turns or another one is watched.
    let facing = Vec3::new(camera.yaw.sin(), -DOWN, camera.yaw.cos()).normalize();
    let looks = Transform::from_translation(Vec3::from_array(camera.at)).looking_to(facing, Vec3::Y);
    // One picture per 1/FPS: the camera is active for the frame in which it is due.
    view.wait -= clock.dt;
    let due = view.wait <= 0.0;
    if due {
        view.wait = (view.wait + 1.0 / FPS).max(0.0);
    }
    for (_, mut transform, mut c) in cameras.iter_mut() {
        *transform = looks;
        c.is_active = due;
    }
    view.of = Some(camera.id);

    // Sized and placed on the output, as the stage places its own pictures: the output is the window, or the picture a play draws.
    let (shown, at) = layout(screen.0);
    for (_, mut sprite, mut transform) in sprites.iter_mut() {
        if sprite.image != image {
            sprite.image = image.clone();
        }
        sprite.custom_size = Some(shown);
        transform.translation = at;
    }
}

/// An image the camera draws into, nearest-filtered when it is shown.
fn picture(size: UVec2) -> Image {
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = ImageSampler::nearest();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a window the sprite still has a size, and it lies inside the output: no window, a picture drawn by a play, or a window
    /// with a scale other than one all take the same numbers.
    #[test]
    fn the_picture_lies_inside_any_output() {
        for screen in [UVec2::new(960, 540), UVec2::new(1920, 1080), UVec2::new(1280, 720), UVec2::new(640, 360), UVec2::new(2560, 1440)] {
            let (shown, at) = layout(screen);
            assert!(shown.x > 0.0 && shown.y > 0.0, "{screen}: no size");
            let half = screen.as_vec2() / 2.0;
            assert!(at.x - shown.x / 2.0 >= -half.x && at.x + shown.x / 2.0 <= half.x, "{screen}: off the side: {at} {shown}");
            assert!(at.y - shown.y / 2.0 >= -half.y && at.y + shown.y / 2.0 <= half.y, "{screen}: off the top or bottom: {at} {shown}");
            assert!(at.x > 0.0 && at.y < 0.0, "{screen}: not bottom right: {at}");
        }
    }

    /// The picture is the full size or half of it, so that its pixels are not blurred.
    #[test]
    fn the_picture_is_full_size_or_half_so_its_pixels_stay_whole() {
        for screen in [UVec2::new(960, 540), UVec2::new(1920, 1080), UVec2::new(2560, 1440)] {
            let (shown, _) = layout(screen);
            assert!(shown == SIZE.as_vec2() || shown == SIZE.as_vec2() / 2.0, "{screen}: {shown}");
        }
    }

    /// The menu sits in the middle half of the screen: the picture does not cover it, at 960x540 and at 1920x1080.
    #[test]
    fn the_picture_does_not_cover_the_menu() {
        for screen in [UVec2::new(960, 540), UVec2::new(1920, 1080)] {
            let (shown, at) = layout(screen);
            let left = screen.x as f32 / 2.0 + at.x - shown.x / 2.0;
            assert!(left >= screen.x as f32 * 0.75, "{screen}: the picture starts at {left}, inside the menu");
        }
    }

    /// Nothing within the near plane is drawn, which leaves out the camera's own mount and lamp at the lens.
    #[test]
    fn the_lens_leaves_out_its_own_mount_and_lamp() {
        let lamp = Vec3::new(0.0, -0.09, -0.08).length();
        assert!(NEAR > lamp, "the lamp is {lamp} m from the lens and must be inside the near plane");
    }
}
