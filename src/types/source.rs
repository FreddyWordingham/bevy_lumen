use bevy::prelude::*;

use crate::components::PointLight;

#[derive(Clone, Copy)]
pub(crate) struct Source {
    /// Point lights store their position and the sun stores the displacement towards it.
    pub(crate) position_or_direction: Vec3,

    pub(crate) radius: f32,
    pub(crate) radiance: Vec3,
    pub(crate) shadows: bool,

    /// An optional caster owner excluded by the emitter.
    pub(crate) excluded_owner: Option<Entity>,
}

impl Source {
    /// Use the same height and shadow rules on both sides of the camera edge.
    pub(crate) fn point(light: &PointLight, world_position: Vec2, radiance: Vec3, excluded_owner: Option<Entity>) -> Self {
        let emitter_height = light.height;

        Self {
            position_or_direction: world_position.extend(if emitter_height.is_finite() { emitter_height } else { 0.0 }),
            radius: light.radius,
            radiance,
            excluded_owner,
            shadows: light.shadows && emitter_height.is_finite() && emitter_height > 0.0,
        }
    }
}
