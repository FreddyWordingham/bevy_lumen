use bevy::{
    core_pipeline::{Core2dSystems, schedule::Core2d},
    prelude::*,
    render::{ExtractSchedule, RenderApp},
};

use crate::{
    resources::Frames,
    systems::{draw, extract},
};

/// Install the GPU renderer when a render world exists.
pub(crate) fn install_renderer(app: &mut App) {
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };

    render
        .init_resource::<Frames>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Core2d,
            draw.after(Core2dSystems::MainPass).before(Core2dSystems::EarlyPostProcess),
        );
}
