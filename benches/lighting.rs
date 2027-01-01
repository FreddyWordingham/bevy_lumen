//! Measure extraction, CPU update and GPU completion for each offscreen lighting scene.

mod common;

#[path = "common/scene.rs"]
mod scene;

use std::time::Instant;

use bevy::{
    camera::RenderTarget,
    diagnostic::FrameCount,
    log::LogPlugin,
    prelude::*,
    render::{
        RenderApp, RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{PollType, TextureFormat},
        renderer::{RenderAdapterInfo, RenderDevice},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use bevy_lumen::prelude::*;
use common::{Settings, report};
use scene::{CASES, Case, Scene};

/// Record the latest render extraction time in nanoseconds.
#[derive(Resource, Default)]
struct Extraction(u128);

fn setup() -> (App, Scene, RenderDevice) {
    let mut app = App::new();

    // Use an offscreen target and drive each frame from this thread.
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<PipelinedRenderingPlugin>()
            .disable::<LogPlugin>(),
    )
    .add_plugins(LumenPlugin);

    // Finish plugin setup manually because the benchmark never calls `App::run`.
    app.finish();
    app.cleanup();

    // Time Bevy's complete extraction step, including the lighting plugin.
    let render_app = app.sub_app_mut(RenderApp);
    let mut extract_frame = render_app.take_extract().expect("missing Bevy extraction");

    render_app
        .init_resource::<Extraction>()
        .set_extract(move |main_world, render_world| {
            let start = Instant::now();
            extract_frame(main_world, render_world);
            render_world.resource_mut::<Extraction>().0 = start.elapsed().as_nanos();
        });

    // Render every case at the same resolution.
    let world = app.world_mut();
    let scene = Scene::new(world);
    let target =
        world
            .resource_mut::<Assets<Image>>()
            .add(Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None));
    world.entity_mut(scene.camera).insert(RenderTarget::Image(target.into()));

    // Record the graphics adapter separately from the timing data.
    let device = world.resource::<RenderDevice>().clone();
    let adapter_info = world.resource::<RenderAdapterInfo>();
    eprintln!("{} {:?} 1280x720", adapter_info.name, adapter_info.backend);

    assert!(
        device.limits().max_texture_dimension_2d >= 4096,
        "Fit1200 requires a 4096 atlas",
    );

    (app, scene, device)
}

/// Validate the work published for a measured frame.
fn validate(world: &World, camera: Entity, case: Case, source_frame: u32) {
    let stats = world.resource::<LightingStats>();

    // The main world sees the statistics for the previous extraction.
    assert_eq!(stats.source_frame(), Some(source_frame));

    if case == Case::Off {
        assert!(stats.get(camera).is_none());
        return;
    }

    let camera_stats = stats.get(camera).expect("missing lighting pass");
    let expected_receivers = if case.receivers() { 1200 } else { 0 };
    assert_eq!(
        (camera_stats.visible_receivers, camera_stats.drawn_receivers),
        (expected_receivers, expected_receivers)
    );

    // All receivers share a single sprite image.
    let expected_batches = usize::from(case.receivers());
    assert_eq!(
        (camera_stats.receiver_batches, camera_stats.receiver_bind_groups),
        (expected_batches, expected_batches)
    );

    // Every room has a roof, but only the daytime case produces directional shadows.
    assert_eq!(camera_stats.visible_roofs, 300);
    assert_eq!(camera_stats.directional_triangles > 0, case == Case::Day);

    let expected_atlas_size = if case == Case::Fit1200 { 4096 } else { 2048 };
    assert_eq!(camera_stats.atlas_size, expected_atlas_size);
    assert_eq!(camera_stats.atlas_capacity, usize::from(expected_atlas_size / 64).pow(2));

    // With 1,200 lights, the 2,048-pixel atlas fits 1,024 minimum tiles and leaves 176 lights without one.
    assert_eq!(camera_stats.visible_lights, case.lights());

    let expected_dropped = if case == Case::Drop1200 { 176 } else { 0 };
    let expected_fallback = if case == Case::Fallback1200 { 176 } else { 0 };
    assert_eq!(
        (camera_stats.dropped_lights, camera_stats.fallback_lights),
        (expected_dropped, expected_fallback)
    );
    assert_eq!(
        camera_stats.shadowed_lights,
        case.lights() - expected_dropped - expected_fallback
    );

    // Only the adaptive case upgrades some lights to 128-pixel tiles.
    if case == Case::Adaptive {
        assert_eq!(camera_stats.atlas_tiles_by_size, [59, 241, 0, 0, 0, 0]);
    } else {
        assert_eq!(camera_stats.atlas_tiles_by_size[0], camera_stats.shadowed_lights);
    }

    // Each moving door invalidates one cached projection and one tile.
    assert_eq!(camera_stats.atlas_tiles_redrawn, case.moving());
    assert_eq!(camera_stats.atlas_tiles_reused, camera_stats.shadowed_lights - case.moving());
    assert_eq!(camera_stats.shadow_projections, case.moving());
}

fn main() {
    let Some(settings) = Settings::read() else {
        return;
    };

    let (mut app, scene, device) = setup();

    for case in CASES {
        let case_name = format!("{case:?}");
        scene.select(app.world_mut(), case);

        let mut extraction_times_ns = Vec::with_capacity(settings.samples);
        let mut update_times_ns = Vec::with_capacity(settings.samples);
        let mut frame_times_ns = Vec::with_capacity(settings.samples);

        let mut previous_frame = 0;

        // The final untimed frame publishes the statistics from the last timed frame.
        for frame_index in 0..=settings.warmup + settings.samples {
            let start = Instant::now();

            // Alternate between two fixed angles so movement is independent of frame rate.
            scene.animate(app.world_mut(), case, if frame_index % 2 == 0 { 0.35 } else { -0.35 });
            app.update();
            let cpu_time_ns = start.elapsed().as_nanos();

            // Wait for the GPU before recording the total frame time.
            device.poll(PollType::wait_indefinitely()).unwrap();
            let elapsed_with_gpu_ns = start.elapsed().as_nanos();

            // Assertions occur outside the timed interval.
            if frame_index > settings.warmup {
                validate(app.world(), scene.camera, case, previous_frame);
            }

            previous_frame = app.world().resource::<FrameCount>().0;

            if (settings.warmup..settings.warmup + settings.samples).contains(&frame_index) {
                extraction_times_ns.push(app.sub_app(RenderApp).world().resource::<Extraction>().0);
                update_times_ns.push(cpu_time_ns);
                frame_times_ns.push(elapsed_with_gpu_ns);
            }
        }

        // Keep diagnostics on stderr so stdout contains only CSV records.
        if let Some(stats) = app.world().resource::<LightingStats>().get(scene.camera) {
            eprintln!("{case_name} {stats:?}");
        }

        report(&case_name, "extract", 1, &mut extraction_times_ns);
        report(&case_name, "update", 1, &mut update_times_ns);
        report(&case_name, "complete", 1, &mut frame_times_ns);
    }
}
