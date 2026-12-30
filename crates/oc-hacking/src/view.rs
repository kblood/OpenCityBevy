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
    window::PrimaryWindow,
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

/// Keeps the watched camera's view up to date, and removes it when nothing is watched.
pub fn watch_view(
    mut commands: Commands,
    hacks: Res<Hacks>,
    clock: Res<Clock>,
    mut view: ResMut<WatchView>,
    mut images: ResMut<Assets<Image>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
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
            Projection::Perspective(PerspectiveProjection { fov: 62f32.to_radians(), near: 0.08, far: 4000.0, ..default() }),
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

    // Sized and placed on the window bottom right, a whole number of times the picture's size.
    let Some(window) = window else { return };
    let size = window.physical_size().as_vec2();
    let scale = (size.y / 3.0 / SIZE.y as f32).round().max(1.0);
    let shown = SIZE.as_vec2() * scale;
    let at = Vec3::new(size.x / 2.0 - shown.x / 2.0 - MARGIN, -size.y / 2.0 + shown.y / 2.0 + MARGIN, Z);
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
