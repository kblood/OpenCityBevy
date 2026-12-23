//! [`Live`] on the graphics card of a browser. WebGL2 promises only twelve uniform buffers for a shader stage, and Bevy takes most of
//! them, so all of it is one buffer here. [`super::shader::joined`] writes the shader accordingly.

use super::{BULBS, Live, Look, ROOMS, SHADE_ROWS, SHADES};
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
    bulbs: [Vec4; BULBS],
    rooms: [Vec4; 3 * ROOMS],
    shades: [UVec4; SHADES * SHADE_ROWS],
}
impl From<&Live> for Joined {
    fn from(live: &Live) -> Joined {
        let Live { look, dark, bulbs, rooms, shades } = *live;
        Joined { look, dark, bulbs, rooms, shades }
    }
}

#[derive(Resource)]
pub struct LiveBuffers(UniformBuffer<Joined>);
impl Default for LiveBuffers {
    fn default() -> LiveBuffers {
        LiveBuffers(Joined::from(&Live::default()).into())
    }
}
impl LiveBuffers {
    pub(super) fn set(&mut self, live: &Live) {
        self.0.set(live.into());
    }
    pub(super) fn write(&mut self, device: &RenderDevice, queue: &RenderQueue) {
        self.0.write_buffer(device, queue);
    }
    pub(super) fn bound(&self) -> Option<[(u32, &Buffer); 1]> {
        Some([(0, self.0.buffer()?)])
    }
    pub(super) fn sizes() -> [(u32, NonZeroU64); 1] {
        [(0, Joined::min_size())]
    }
}
