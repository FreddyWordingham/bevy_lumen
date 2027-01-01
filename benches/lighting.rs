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

/// Elapsed time of the latest render extraction.
#[derive(Resource, Default)]
struct Extraction(u128);

fn setup() -> (App, Scene, RenderDevice) {
    let mut app = App::new();

    // --------------------------------------------------
    // Offscreen renderer
    // --------------------------------------------------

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

    // We drive the application manually.
    app.finish();
    app.cleanup();

    // --------------------------------------------------
    // Measure render extraction
    // --------------------------------------------------

    let render = app.sub_app_mut(RenderApp);

    let mut extract = render.take_extract().expect("missing Bevy extraction");

    render.init_resource::<Extraction>().set_extract(move |main, world| {
        let start = Instant::now();

        extract(main, world);

        world.resource_mut::<Extraction>().0 = start.elapsed().as_nanos();
    });

    // --------------------------------------------------
    // Construct the benchmark scene
    // --------------------------------------------------

    let w = app.world_mut();

    let scene = Scene::new(w);

    let target =
        w.resource_mut::<Assets<Image>>()
            .add(Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None));

    w.entity_mut(scene.camera).insert(RenderTarget::Image(target.into()));

    // --------------------------------------------------
    // Record the rendering hardware
    // --------------------------------------------------

    let device = w.resource::<RenderDevice>().clone();

    let info = w.resource::<RenderAdapterInfo>();

    eprintln!("{} {:?} 1280x720", info.name, info.backend,);

    assert!(
        device.limits().max_texture_dimension_2d >= 4096,
        "Fit1200 requires a 4096 atlas",
    );

    (app, scene, device)
}

/// Validate the work published for a measured frame.
fn validate(w: &World, camera: Entity, case: Case, frame: u32) {
    let stats = w.resource::<LightingStats>();

    // Verify that we are inspecting the expected
    // historical snapshot.
    assert_eq!(stats.source_frame(), Some(frame),);

    // --------------------------------------------------
    // Disabled lighting
    // --------------------------------------------------

    if case == Case::Off {
        assert!(stats.get(camera).is_none());

        return;
    }

    let s = stats.get(camera).expect("missing lighting pass");

    // --------------------------------------------------
    // Shadow receivers
    // --------------------------------------------------

    let receivers = if case.receivers() { 1200 } else { 0 };

    assert_eq!((s.visible_receivers, s.drawn_receivers,), (receivers, receivers,),);

    // The entire fixture uses the same sprite image.
    let groups = usize::from(case.receivers());

    assert_eq!((s.receiver_batches, s.receiver_bind_groups,), (groups, groups,),);

    // --------------------------------------------------
    // Roofs and directional lighting
    // --------------------------------------------------

    assert_eq!(s.visible_roofs, 300);

    assert_eq!(s.directional_triangles > 0, case == Case::Day,);

    // --------------------------------------------------
    // Atlas dimensions
    // --------------------------------------------------

    let size = if case == Case::Fit1200 { 4096 } else { 2048 };

    assert_eq!(s.atlas_size, size);

    assert_eq!(s.atlas_capacity, usize::from(size / 64).pow(2),);

    // --------------------------------------------------
    // Point light admission
    // --------------------------------------------------

    assert_eq!(s.visible_lights, case.lights(),);

    let dropped = if case == Case::Drop1200 { 176 } else { 0 };

    let fallback = if case == Case::Fallback1200 { 176 } else { 0 };

    assert_eq!((s.dropped_lights, s.fallback_lights,), (dropped, fallback,),);

    assert_eq!(s.shadowed_lights, case.lights() - dropped - fallback,);

    // --------------------------------------------------
    // Tile allocation
    // --------------------------------------------------

    if case == Case::Adaptive {
        assert_eq!(s.atlas_tiles_by_size, [59, 241, 0, 0, 0, 0],);
    } else {
        assert_eq!(s.atlas_tiles_by_size[0], s.shadowed_lights,);
    }

    // --------------------------------------------------
    // Cache invalidation
    // --------------------------------------------------

    assert_eq!(s.atlas_tiles_redrawn, case.moving(),);

    assert_eq!(s.atlas_tiles_reused, s.shadowed_lights - case.moving(),);

    assert_eq!(s.shadow_projections, case.moving(),);
}

fn main() {
    let Some(s) = Settings::read() else {
        return;
    };

    let (mut app, scene, device) = setup();

    for case in CASES {
        let name = format!("{case:?}");

        scene.select(app.world_mut(), case);

        let mut extract = Vec::with_capacity(s.samples);
        let mut update = Vec::with_capacity(s.samples);
        let mut complete = Vec::with_capacity(s.samples);

        let mut previous = 0;

        // The final untimed frame publishes
        // the last timed frame.
        for i in 0..=s.warmup + s.samples {
            let start = Instant::now();

            // Deterministic animation independent
            // of the machine's frame rate.
            scene.animate(app.world_mut(), case, if i % 2 == 0 { 0.35 } else { -0.35 });

            app.update();

            let cpu = start.elapsed().as_nanos();

            // Wait for submitted GPU work.
            device.poll(PollType::wait_indefinitely()).unwrap();

            let total = start.elapsed().as_nanos();

            // Assertions occur outside the timed interval.
            if i > s.warmup {
                validate(app.world(), scene.camera, case, previous);
            }

            previous = app.world().resource::<FrameCount>().0;

            if (s.warmup..s.warmup + s.samples).contains(&i) {
                extract.push(app.sub_app(RenderApp).world().resource::<Extraction>().0);

                update.push(cpu);

                complete.push(total);
            }
        }

        // Keep diagnostic information separate
        // from the machine-readable CSV.
        if let Some(stats) = app.world().resource::<LightingStats>().get(scene.camera) {
            eprintln!("{name} {stats:?}");
        }

        report(&name, "extract", 1, &mut extract);

        report(&name, "update", 1, &mut update);

        report(&name, "complete", 1, &mut complete);
    }
}
