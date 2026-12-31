use bevy::{ecs::entity::EntityHashMap, prelude::*};

use crate::types::Frame;

/// Independent frame data for each lighting camera.
#[derive(Resource, Default)]
pub(crate) struct Frames(pub(crate) EntityHashMap<Frame>);
