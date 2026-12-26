//! The way of the HUD's picture to the graphics card. Bevy sends a picture anew as a whole, 0.9 MB, whenever anything on it changes, and
//! that is in most frames. Where the memory for it is slow that holds the drawing up for 0.18 s (docs/COSTS.md, "Windows"). Here only the
//! parts go that are not as they were.

use super::*;
use bevy::{
    asset::AssetId,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems,
        render_asset::{RenderAssets, prepare_assets},
        render_resource::{Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo},
        renderer::RenderQueue,
        texture::GpuImage,
    },
};
use std::ops::Range;

/// Add it after [`HudPlugin`]. Without it, or without a graphics card, the picture goes Bevy's way.
pub struct HudPartsPlugin;

impl HudPartsPlugin {
    /// What `--hud-picture` asks for: `whole` leaves it to Bevy, to compare the two.
    pub fn asked(how: Option<&str>) -> Option<Self> {
        (how == Some("parts")).then_some(Self)
    }
}

impl Plugin for HudPartsPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Parts>()
                .add_systems(ExtractSchedule, hand_over)
                .add_systems(Render, send.in_set(RenderSystems::PrepareAssets).after(prepare_assets::<GpuImage>));
            app.init_resource::<Parts>();
        }
    }
}

/// So many dots are looked at together. The card takes rows of a multiple of 64 dots, so narrower ones would save nothing.
const TILE: (usize, usize) = (64, 16);

#[derive(Debug, PartialEq)]
struct Part {
    area: Area,
    dots: Vec<u8>,
}

/// What has changed on the picture `of` and is not with the graphics card yet, the oldest first.
#[derive(Resource, Default)]
pub(super) struct Parts {
    of: AssetId<Image>,
    list: Vec<Part>,
}

impl Parts {
    /// Brings `shown`, which is as the last picture was, to `dots`, as wide as `width`, and notes what differs in these rows.
    pub(super) fn note(&mut self, of: AssetId<Image>, shown: &mut [u8], dots: &[u8], width: usize, rows: Range<usize>) {
        for area in differing(shown, dots, width, rows) {
            let mut part = Part { area, dots: Vec::with_capacity((area.w * area.h * 4) as usize) };
            for y in area.y..area.y + area.h {
                let from = (y as usize * width + area.x as usize) * 4;
                let row = from..from + area.w as usize * 4;
                shown[row.clone()].copy_from_slice(&dots[row.clone()]);
                part.dots.extend_from_slice(&dots[row]);
            }
            self.add(of, [part]);
        }
        // Nobody has fetched them for long: the whole picture is less.
        if self.list.iter().map(|p| p.dots.len()).sum::<usize>() > shown.len() * 2 {
            let area = Area::new(0, 0, width as i32, (shown.len() / 4 / width) as i32);
            self.list = vec![Part { area, dots: shown.to_vec() }];
        }
    }

    fn add(&mut self, of: AssetId<Image>, parts: impl IntoIterator<Item = Part>) {
        // A new picture goes to the card as a whole, with all that is on it.
        if self.of != of {
            (self.of, self.list) = (of, Vec::new());
        }
        self.list.extend(parts);
    }
}

/// The parts of two pictures that are not the same, in whole tiles; those beside and below each other in one.
fn differing(a: &[u8], b: &[u8], width: usize, rows: Range<usize>) -> Vec<Area> {
    let mut found: Vec<Area> = Vec::new();
    for top in rows.clone().step_by(TILE.1) {
        let below = (top + TILE.1).min(rows.end);
        let differs = |left: usize| {
            let right = (left + TILE.0).min(width);
            (top..below).any(|y| {
                let row = (y * width + left) * 4..(y * width + right) * 4;
                a[row.clone()] != b[row]
            })
        };
        let mut left = 0;
        while left < width {
            let from = left;
            while left < width && differs(left) {
                left += TILE.0;
            }
            if left > from {
                let area = Area::new(from as i32, top as i32, (left.min(width) - from) as i32, (below - top) as i32);
                match found.iter_mut().find(|f| f.x == area.x && f.w == area.w && f.y + f.h == area.y) {
                    Some(above) => above.h += area.h,
                    None => found.push(area),
                }
            } else {
                left += TILE.0;
            }
        }
    }
    found
}

fn hand_over(mut main: ResMut<MainWorld>, mut parts: ResMut<Parts>) {
    if let Some(mut new) = main.get_resource_mut::<Parts>()
        && !new.list.is_empty()
    {
        let list = std::mem::take(&mut new.list);
        parts.add(new.of, list);
    }
}

fn send(mut parts: ResMut<Parts>, images: Option<Res<RenderAssets<GpuImage>>>, queue: Option<Res<RenderQueue>>) {
    let (Some(images), Some(queue)) = (images, queue) else { return };
    // Until the card has the picture the parts wait.
    let Some(image) = images.get(parts.of) else { return };
    for Part { area, dots } in parts.list.drain(..) {
        let (x, y, width, height) = (area.x as u32, area.y as u32, area.w as u32, area.h as u32);
        queue.write_texture(
            TexelCopyTextureInfo { origin: Origin3d { x, y, z: 0 }, ..image.texture.as_image_copy() },
            &dots,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::uuid::Uuid;

    const WIDE: usize = 200;
    const HIGH: usize = 90;

    fn picture(n: u128) -> AssetId<Image> {
        AssetId::Uuid { uuid: Uuid::from_u128(n) }
    }

    fn paint(dots: &mut [u8], area: Area, ink: u8) {
        for y in area.y..area.y + area.h {
            dots[(y as usize * WIDE + area.x as usize) * 4..][..area.w as usize * 4].fill(ink);
        }
    }

    /// What the card shows after it has got these.
    fn lay(on: &mut [u8], parts: &mut Parts) {
        for Part { area, dots } in parts.list.drain(..) {
            for (row, y) in dots.chunks(area.w as usize * 4).zip(area.y as usize..) {
                on[(y * WIDE + area.x as usize) * 4..][..row.len()].copy_from_slice(row);
            }
        }
    }

    #[test]
    fn only_what_changed_goes_and_the_card_shows_the_same() {
        let mut dots = vec![0; WIDE * HIGH * 4];
        let (mut shown, mut card, mut parts) = (dots.clone(), dots.clone(), Parts::default());
        parts.note(picture(1), &mut shown, &dots, WIDE, 0..HIGH);
        assert!(parts.list.is_empty(), "painted again, but the same");

        // One in the corner over two rows of tiles, one dot at the far edge, where tiles are cut.
        paint(&mut dots, Area::new(3, 10, 50, 20), 9);
        paint(&mut dots, Area::new(199, 89, 1, 1), 7);
        parts.note(picture(1), &mut shown, &dots, WIDE, 0..HIGH);
        let areas: Vec<Area> = parts.list.iter().map(|p| p.area).collect();
        assert_eq!(areas, [Area::new(0, 0, 64, 32), Area::new(192, 80, 8, 10)]);
        lay(&mut card, &mut parts);
        assert!(card == dots && shown == dots);

        // Two pictures before the card gets any: the later one is on top. Rows not named are left alone.
        for ink in [1, 2] {
            paint(&mut dots, Area::new(60, 40, 10, 10), ink);
            parts.note(picture(1), &mut shown, &dots, WIDE, 40..50);
        }
        assert_eq!(parts.list[1].area, Area::new(0, 40, 128, 10));
        lay(&mut card, &mut parts);
        assert!(card == dots);
    }

    #[test]
    fn what_nobody_fetches_does_not_pile_up_and_another_picture_begins_anew() {
        let mut dots = vec![0; WIDE * HIGH * 4];
        let (mut shown, mut card, mut parts) = (dots.clone(), dots.clone(), Parts::default());
        for ink in 1..100 {
            paint(&mut dots, Area::new(0, 0, 150, 60), ink);
            parts.note(picture(1), &mut shown, &dots, WIDE, 0..60);
            assert!(parts.list.iter().map(|p| p.dots.len()).sum::<usize>() <= dots.len() * 2);
        }
        lay(&mut card, &mut parts);
        assert!(card == dots);

        paint(&mut dots, Area::new(0, 0, 1, 1), 200);
        parts.note(picture(1), &mut shown, &dots, WIDE, 0..1);
        paint(&mut dots, Area::new(0, 0, 1, 1), 201);
        parts.note(picture(2), &mut shown, &dots, WIDE, 0..1);
        assert_eq!((parts.of, parts.list.len()), (picture(2), 1));
    }
}
