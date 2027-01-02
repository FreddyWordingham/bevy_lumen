use bevy::prelude::*;

/// Insert this resource to display lighting gizmos.
/// Remove it to hide them.
///
/// Each colour enables one layer.
/// A value of None hides that layer.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct LumenGizmos {
    /// World-space footprints used to cast shadows.
    pub shadow_casters: Option<Color>,
    /// Sprite rectangles including transparent padding.
    pub shadow_receivers: Option<Color>,
    /// Configured point light ranges.
    pub point_light_radii: Option<Color>,
    /// Sample positions for anchored receivers.
    pub light_anchors: Option<Color>,
    /// Boundaries of roof patches with positive coverage.
    pub roofs: Option<Color>,
}

impl Default for LumenGizmos {
    fn default() -> Self {
        Self {
            shadow_casters: Some(Color::srgb(1.0, 0.05, 0.8)),
            shadow_receivers: None,
            point_light_radii: None,
            light_anchors: None,
            roofs: None,
        }
    }
}

impl LumenGizmos {
    /// Show all five layers in distinct colours.
    #[must_use]
    pub fn all() -> Self {
        Self {
            shadow_receivers: Some(Color::srgb(0.0, 0.95, 1.0)),
            point_light_radii: Some(Color::srgb(1.0, 0.75, 0.1)),
            light_anchors: Some(Color::srgb(0.2, 1.0, 0.25)),
            roofs: Some(Color::srgb(0.55, 0.4, 1.0)),
            ..default()
        }
    }
}
