//! Long bodies that wind.
use crate::{
    beast::Beast,
    pose::{Pose, Turns},
};
#[derive(Clone, Debug)]
pub(crate) struct Rig {}
pub(crate) fn pose(_: &Rig, _: &Beast, _: Pose, _: f32, _: &mut Turns) {}
