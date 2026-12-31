use bevy::prelude::*;

#[cfg(feature = "render")]
use crate::utils::install_renderer;
use crate::{
    resources::{IlluminationGrid, Lighting, LightingSettings, ShadowIndex},
    sets::{LumenFixedUpdateSet, LumenPostUpdateSet},
    systems::{sync_grid_lights, sync_shadow_casters},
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

        // Visual shadow geometry.
        app.init_resource::<ShadowIndex>()
            .configure_sets(PostUpdate, LumenPostUpdateSet::SyncCasters.after(TransformSystems::Propagate))
            .add_systems(PostUpdate, sync_shadow_casters.in_set(LumenPostUpdateSet::SyncCasters));

        // Optional GPU renderer.
        #[cfg(feature = "render")]
        install_renderer(app);

        // Gameplay illumination grid.
        app.configure_sets(
            FixedUpdate,
            (LumenFixedUpdateSet::Sync, LumenFixedUpdateSet::Commit)
                .chain()
                .run_if(resource_exists::<IlluminationGrid>),
        )
        .add_systems(FixedUpdate, sync_grid_lights.in_set(LumenFixedUpdateSet::Sync));
    }
}
