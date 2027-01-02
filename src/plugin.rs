#[cfg(feature = "gizmos")]
use bevy::camera::{CameraUpdateSystems, visibility::VisibilitySystems};
use bevy::prelude::*;

#[cfg(feature = "gizmos")]
use crate::{resources::LumenGizmos, systems::draw_gizmos};
use crate::{
    resources::{IlluminationGrid, Lighting, LightingSettings, RoofIndex, ShadowIndex},
    sets::{LumenFixedUpdateSet, LumenPostUpdateSet},
    systems::{sync_grid_lights, sync_roofs, sync_shadow_casters},
    utils::install_renderer,
};

/// Install 2D lighting after Bevy's `DefaultPlugins`.
///
/// Add [`crate::LumenCamera`] to each lit camera.
///
/// If a gameplay grid is present, supply a commit system in [`crate::LumenFixedUpdateSet::Commit`].
pub struct LumenPlugin;

impl Plugin for LumenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightingSettings>();

        if !app.world().contains_resource::<Lighting>() {
            let settings = app.world().resource::<LightingSettings>();
            let lighting = Lighting::at_time(0.5, settings);
            app.insert_resource(lighting);
        }

        // Update world-space outlines after Bevy propagates parent transforms.
        app.init_resource::<ShadowIndex>()
            .init_resource::<RoofIndex>()
            .configure_sets(PostUpdate, LumenPostUpdateSet::SyncCasters.after(TransformSystems::Propagate))
            .add_systems(
                PostUpdate,
                (sync_shadow_casters, sync_roofs).in_set(LumenPostUpdateSet::SyncCasters),
            );

        install_renderer(app);

        // Stage tagged lights before the game commits its map changes.
        app.configure_sets(
            FixedUpdate,
            (LumenFixedUpdateSet::Sync, LumenFixedUpdateSet::Commit)
                .chain()
                .run_if(resource_exists::<IlluminationGrid>),
        )
        .add_systems(FixedUpdate, sync_grid_lights.in_set(LumenFixedUpdateSet::Sync));

        #[cfg(feature = "gizmos")]
        app.add_systems(
            PostUpdate,
            draw_gizmos
                .after(LumenPostUpdateSet::SyncCasters)
                .after(CameraUpdateSystems)
                .after(VisibilitySystems::MarkNewlyHiddenEntitiesInvisible)
                .run_if(resource_exists::<LumenGizmos>)
                .run_if(resource_exists::<GizmoConfigStore>),
        );
    }
}
