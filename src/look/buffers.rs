//! [`Live`] on the graphics card: a buffer for each part, with the numbers that `assets/sky/retro.wesl` gives them.

use super::{BULBS, Live, Look, ROOMS, SEATED, SHADE_ROWS, SHADES};
use bevy::{
    prelude::*,
    render::{
        render_resource::{Buffer, ShaderType, UniformBuffer},
        renderer::{RenderDevice, RenderQueue},
    },
};
use std::num::NonZeroU64;

#[derive(Resource)]
pub struct LiveBuffers {
    look: UniformBuffer<Look>,
    dark: UniformBuffer<[Vec4; 3]>,
    bulbs: UniformBuffer<[Vec4; BULBS + SEATED]>,
    rooms: UniformBuffer<[Vec4; 3 * ROOMS]>,
    shades: UniformBuffer<[UVec4; SHADES * SHADE_ROWS]>,
    blocks: UniformBuffer<[Vec4; 4]>,
}
impl Default for LiveBuffers {
    fn default() -> LiveBuffers {
        let live = Live::default();
        let Live { look, rooms, shades, blocks, .. } = live;
        LiveBuffers {
            look: look.into(),
            dark: live.ground().into(),
            bulbs: live.points().into(),
            rooms: rooms.into(),
            shades: shades.into(),
            blocks: blocks.into(),
        }
    }
}
impl LiveBuffers {
    pub(super) fn set(&mut self, live: &Live) {
        self.look.set(live.look);
        self.dark.set(live.ground());
        self.bulbs.set(live.points());
        self.rooms.set(live.rooms);
        self.shades.set(live.shades);
        self.blocks.set(live.blocks);
    }

    pub(super) fn write(&mut self, device: &RenderDevice, queue: &RenderQueue) {
        self.look.write_buffer(device, queue);
        self.dark.write_buffer(device, queue);
        self.bulbs.write_buffer(device, queue);
        self.rooms.write_buffer(device, queue);
        self.shades.write_buffer(device, queue);
        self.blocks.write_buffer(device, queue);
    }

    /// Each with its number in the shader, when they are there: the same for both materials.
    pub(super) fn bound(&self, _soft: bool) -> Option<[(u32, &Buffer); 6]> {
        Some([
            (0, self.look.buffer()?),
            (5, self.dark.buffer()?),
            (6, self.bulbs.buffer()?),
            (7, self.rooms.buffer()?),
            (9, self.shades.buffer()?),
            (11, self.blocks.buffer()?),
        ])
    }

    pub(super) fn sizes() -> [(u32, NonZeroU64); 6] {
        [
            (0, Look::min_size()),
            (5, <[Vec4; 3]>::min_size()),
            (6, <[Vec4; BULBS + SEATED]>::min_size()),
            (7, <[Vec4; 3 * ROOMS]>::min_size()),
            (9, <[UVec4; SHADES * SHADE_ROWS]>::min_size()),
            (11, <[Vec4; 4]>::min_size()),
        ]
    }
}
