use bevy::{
    core_pipeline::{Core2dSystems, schedule::Core2d},
    prelude::*,
    render::{ExtractSchedule, RenderApp},
};

use crate::{
    resources::{Frames, LightingStats},
    systems::{draw, extract},
};

/// Install the GPU renderer when a render world exists.
pub(crate) fn install_renderer(app: &mut App) {
    // Public diagnostics belong to the main world.
    app.init_resource::<LightingStats>();

    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };

    render
        .init_resource::<Frames>()
        // Publish the previous frame before reusing
        // its buffers for the next extraction.
        .add_systems(ExtractSchedule, (LightingStats::publish, extract).chain())
        .add_systems(
            Core2d,
            draw.after(Core2dSystems::MainPass).before(Core2dSystems::EarlyPostProcess),
        );
}
