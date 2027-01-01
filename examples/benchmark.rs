#[path = "../benches/common/scene.rs"]
mod scene;

use bevy::prelude::*;
use bevy_lumen::prelude::*;
use scene::{CASES, Scene};

fn main() {
    let mut app = App::new();

    app.add_plugins((DefaultPlugins, LumenPlugin));

    let scene = Scene::new(app.world_mut());

    let mut i = 0;

    scene.select(app.world_mut(), CASES[i]);

    app.add_systems(Update, move |world: &mut World| {
        // Cycle through the benchmark cases.
        if world.resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Space) {
            i = (i + 1) % CASES.len();

            scene.select(world, CASES[i]);
        }

        let angle = world.resource::<Time>().elapsed_secs() * 1.6;

        scene.animate(world, CASES[i], angle);

        let stats = world
            .resource::<LightingStats>()
            .get(scene.camera)
            .copied()
            .unwrap_or_default();

        let title = format!(
            "{:?} | {} lights | {} redrawn | \
                 {} reused | {} dropped | \
                 {} fallback | Space: next",
            CASES[i],
            stats.rendered_lights(),
            stats.atlas_tiles_redrawn,
            stats.atlas_tiles_reused,
            stats.dropped_lights,
            stats.fallback_lights,
        );

        if let Ok(mut window) = world.query::<&mut Window>().single_mut(world)
            && window.title != title
        {
            window.title = title;
        }
    });

    app.run();
}
