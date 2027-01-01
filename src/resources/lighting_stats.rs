use std::mem;

use bevy::{diagnostic::FrameCount, ecs::entity::EntityHashMap, prelude::*, render::MainWorld};

use crate::resources::{CameraLightingStats, Frames};

/// Main-world snapshot of the previous render extraction's encoded lighting passes.
///
/// Read in `Update` using the main-world camera entity.
///
/// The snapshot starts empty.
/// Views that skip the lighting pass have no entry in that snapshot.
///
/// A removed view can still appear in a report for an earlier frame.
#[derive(Resource, Default, Debug)]
pub struct LightingStats {
    source_frame: Option<u32>,
    cameras: EntityHashMap<CameraLightingStats>,
}

impl LightingStats {
    /// Bevy's frame count at source extraction, if available.
    #[must_use]
    pub const fn source_frame(&self) -> Option<u32> {
        self.source_frame
    }

    /// Look up a camera by its main-world entity.
    #[must_use]
    pub fn get(&self, camera: Entity) -> Option<&CameraLightingStats> {
        self.cameras.get(&camera)
    }

    /// Visit every encoded camera.
    ///
    /// A light in two views counts in each.
    pub fn iter(&self) -> impl Iterator<Item = (Entity, &CameraLightingStats)> {
        self.cameras.iter().map(|(&camera_entity, stats)| (camera_entity, stats))
    }

    // Publish before extraction reuses or drops the previous camera frames.
    #[allow(clippy::needless_pass_by_value)]
    pub(crate) fn publish(
        mut main_world: ResMut<MainWorld>,
        camera_frames: Res<Frames>,
        mut previous_frame: Local<Option<u32>>,
    ) {
        let current_frame = main_world.get_resource::<FrameCount>().map(|frame_count| frame_count.0);
        let mut stats = main_world.resource_mut::<Self>();

        stats.source_frame = mem::replace(&mut *previous_frame, current_frame);
        stats.cameras.clear();

        for (&camera_entity, frame) in &camera_frames.0 {
            if frame.encoded {
                stats.cameras.insert(camera_entity, frame.stats);
            }
        }
    }
}
