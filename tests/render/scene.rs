//! Render each test scene through an offscreen camera.

use std::time::{Duration, Instant};

use bevy::{
    camera::RenderTarget,
    diagnostic::FrameCount,
    log::LogPlugin,
    prelude::*,
    render::{
        RenderApp, RenderPlugin,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{PipelineCache, PollType, TextureFormat},
        renderer::RenderDevice,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Resource, Default)]
struct Capture(Option<Image>);

pub(super) struct Scene {
    app: App,
    render_target: Handle<Image>,
    pub(super) camera: Entity,
}

impl Scene {
    pub(super) fn new() -> Self {
        let mut app = App::new();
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
        .insert_resource(ClearColor(Color::WHITE))
        .insert_resource(Lighting {
            outdoor_ambient: Vec3::splat(0.05),
            indoor_ambient: Vec3::splat(0.15),
            max_shadow_length: 32.0,
            ..Lighting::at_time(0.0, &default())
        })
        .add_plugins(LumenPlugin)
        .init_resource::<Capture>();

        app.finish();
        app.cleanup();

        let world = app.world_mut();
        let render_target =
            world
                .resource_mut::<Assets<Image>>()
                .add(Image::new_target_texture(128, 64, TextureFormat::Rgba8UnormSrgb, None));
        let camera = world
            .spawn((
                Camera2d,
                Msaa::Off,
                LumenCamera::default(),
                ShadowAtlasSettings {
                    atlas_size: 256,
                    ..default()
                },
                RenderTarget::Image(render_target.clone().into()),
            ))
            .id();
        let mut scene = Self {
            app,
            render_target,
            camera,
        };

        // Let Bevy prepare the target, camera and default white sprite texture.
        scene.frame();
        scene.frame();
        scene
    }

    pub(super) fn world(&mut self) -> &mut World {
        self.app.world_mut()
    }

    pub(super) fn frame(&mut self) {
        self.app.update();
        self.app
            .world()
            .resource::<RenderDevice>()
            .poll(PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(10)),
            })
            .unwrap();
    }

    // The next frame publishes the report for the frame that rendered the change.
    // Waiting longer would hide one-off cache misses and redraws.
    pub(super) fn report(&mut self) -> &LightingStats {
        self.frame();
        let source_frame = self.app.world().resource::<FrameCount>().0;
        self.frame();

        let stats = self.app.world().resource::<LightingStats>();
        assert_eq!(stats.source_frame(), Some(source_frame));
        stats
    }

    pub(super) fn stats(&mut self) -> CameraLightingStats {
        let camera_entity = self.camera;
        *self.report().get(camera_entity).expect("expected an encoded lighting pass")
    }

    pub(super) fn capture(&mut self) -> Image {
        // A new sprite or alpha mode can queue a new Bevy pipeline.
        // Even synchronous compilation can stall while Bevy loads an embedded shader.
        let capture_started = Instant::now();
        loop {
            self.frame();
            let pipeline_cache = self.app.sub_app(RenderApp).world().resource::<PipelineCache>();
            if pipeline_cache.waiting_pipelines().next().is_none() {
                break;
            }
            assert!(
                capture_started.elapsed() < Duration::from_secs(10),
                "render pipelines did not become ready"
            );
        }

        self.app
            .world_mut()
            .spawn(Screenshot::image(self.render_target.clone()))
            .observe(|captured: On<ScreenshotCaptured>, mut screenshot: ResMut<Capture>| {
                screenshot.0 = Some(captured.image.clone());
            });

        while capture_started.elapsed() < Duration::from_secs(15) {
            self.frame();
            if let Some(image) = self.world().resource_mut::<Capture>().0.take() {
                return image;
            }
        }

        panic!("timed out waiting for the offscreen image");
    }

    pub(super) fn lamp(&mut self, world_x: f32, radius: f32) -> Entity {
        self.world()
            .spawn((
                PointLight {
                    radius,
                    height: 4.0,
                    intensity: 1.0,
                    ..default()
                },
                Transform::from_xyz(world_x, 0.0, 0.0),
            ))
            .id()
    }

    pub(super) fn wall(&mut self, world_x: f32) -> Entity {
        self.world()
            .spawn((
                ShadowCaster::new(OccluderShape::Rect(vec2(4.0, 20.0)), 22.0, ShadowMobility::Dynamic),
                Transform::from_xyz(world_x, 0.0, 0.0),
            ))
            .id()
    }

    pub(super) fn sprite(&mut self, receiver: ShadowReceiver) -> Entity {
        self.world()
            .spawn((Sprite::from_color(Color::WHITE, Vec2::splat(8.0)), receiver))
            .id()
    }
}

// Probe the middle scanline at one pixel per metre, away from mask edges.
// Allow for sRGB conversion, texture filtering and 8-bit quantisation.
#[track_caller]
pub(super) fn expect_grey(image: &Image, column: u32, expected_brightness: f32) {
    expect_rgb(image, column, Vec3::splat(expected_brightness));
}

#[track_caller]
pub(super) fn expect_rgb(image: &Image, column: u32, expected_rgb: Vec3) {
    let pixel = image.get_color_at(column, 32).unwrap().to_linear();
    let actual_rgb = vec3(pixel.red, pixel.green, pixel.blue);
    assert!(
        actual_rgb.abs_diff_eq(expected_rgb, 0.025),
        "column {column}: expected linear RGB {expected_rgb}, got {actual_rgb}"
    );
}
