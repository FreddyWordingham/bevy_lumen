//! Cycle through the renderer benchmark scenes and inspect their lighting statistics.

#[path = "../benches/common/scene.rs"]
mod scene;

use bevy::prelude::*;
use bevy_lumen::prelude::*;
use scene::{CASES, Scene};

fn main() {
    let mut app = App::new();
    app.add_plugins((DefaultPlugins, LumenPlugin));

    let scene = Scene::new(app.world_mut());
    let mut case_index = 0;
    scene.select(app.world_mut(), CASES[case_index]);

    app.add_systems(Update, move |world: &mut World| {
        // Cycle through the benchmark cases.
        if world.resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Space) {
            case_index = (case_index + 1) % CASES.len();
            scene.select(world, CASES[case_index]);
        }

        let door_angle = world.resource::<Time>().elapsed_secs() * 1.6;
        scene.animate(world, CASES[case_index], door_angle);

        let camera_stats = world
            .resource::<LightingStats>()
            .get(scene.camera)
            .copied()
            .unwrap_or_default();
        let window_title = format!(
            "{:?} | {} lights | {} redrawn | \
                 {} reused | {} dropped | \
                 {} fallback | Space: next",
            CASES[case_index],
            camera_stats.rendered_lights(),
            camera_stats.atlas_tiles_redrawn,
            camera_stats.atlas_tiles_reused,
            camera_stats.dropped_lights,
            camera_stats.fallback_lights,
        );

        if let Ok(mut window) = world.query::<&mut Window>().single_mut(world)
            && window.title != window_title
        {
            window.title = window_title;
        }
    });

    app.run();
}
