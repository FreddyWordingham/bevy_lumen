use bevy::prelude::*;

use crate::{
    resources::{IlluminationGrid, Lighting, LightingSettings},
    sets::LumenFixedUpdateSet,
    systems::sync_grid_lights,
};

pub struct LumenPlugin;

impl Plugin for LumenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightingSettings>();

        if !app.world().contains_resource::<Lighting>() {
            let settings = app.world().resource::<LightingSettings>();

            let lighting = Lighting::at_time(0.5, settings);

            app.insert_resource(lighting);
        }

        app.configure_sets(
            FixedUpdate,
            (LumenFixedUpdateSet::Sync, LumenFixedUpdateSet::Commit)
                .chain()
                .run_if(resource_exists::<IlluminationGrid>),
        )
        .add_systems(FixedUpdate, sync_grid_lights.in_set(LumenFixedUpdateSet::Sync));
    }
}
