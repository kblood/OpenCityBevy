//! [`Live`] on the graphics card of a browser. WebGL2 promises only twelve uniform buffers for a shader stage, and Bevy takes most of
//! them, so all of it is one buffer here. [`super::shader::joined`] writes the shader accordingly.
//!
//! There are two of them, alike but for `soft`. On a desktop what is blended has a program of its own. A browser takes seconds to build
//! this one, so there both materials share it, and each brings the buffer that says which of them it is.

use super::{BULBS, Live, Look, ROOMS, SEATED, SHADE_ROWS, SHADES};
use bevy::{
    prelude::*,
    render::{
        render_resource::{Buffer, ShaderType, UniformBuffer},
        renderer::{RenderDevice, RenderQueue},
    },
};
use std::num::NonZeroU64;

/// In the order in which the shader declares them.
#[derive(ShaderType, Clone, Copy)]
struct Joined {
    look: Look,
    dark: [Vec4; 2],
    bulbs: [Vec4; BULBS + SEATED],
    rooms: [Vec4; 3 * ROOMS],
    shades: [UVec4; SHADES * SHADE_ROWS],
    blocks: [Vec4; 4],
    /// x: 1 for what is blended.
    soft: Vec4,
}
impl Joined {
    fn both(live: &Live) -> [Joined; 2] {
        let Live { look, dark, rooms, shades, blocks, .. } = *live;
        let bulbs = live.points();
        [0.0, 1.0].map(|soft| Joined { look, dark, bulbs, rooms, shades, blocks, soft: Vec4::splat(soft) })
    }
}

#[derive(Resource)]
pub struct LiveBuffers([UniformBuffer<Joined>; 2]);
impl Default for LiveBuffers {
    fn default() -> LiveBuffers {
        LiveBuffers(Joined::both(&Live::default()).map(UniformBuffer::from))
    }
}
impl LiveBuffers {
    pub(super) fn set(&mut self, live: &Live) {
        for (buffer, live) in self.0.iter_mut().zip(Joined::both(live)) {
            buffer.set(live);
        }
    }
    pub(super) fn write(&mut self, device: &RenderDevice, queue: &RenderQueue) {
        for buffer in &mut self.0 {
            buffer.write_buffer(device, queue);
        }
    }
    pub(super) fn bound(&self, soft: bool) -> Option<[(u32, &Buffer); 1]> {
        Some([(0, self.0[soft as usize].buffer()?)])
    }
    pub(super) fn sizes() -> [(u32, NonZeroU64); 1] {
        [(0, Joined::min_size())]
    }
}
