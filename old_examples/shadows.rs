//! Inspect projected shadow triangles under a moving lamp or a directional sun.

use std::f32::consts::TAU;

use bevy::{
    camera::{CameraUpdateSystems, ScalingMode},
    ecs::entity::EntityHashSet,
    mesh::PrimitiveTopology,
    prelude::*,
    text::FontSize,
};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Resource)]
struct Preview {
    use_point_light: bool,
    day_fraction: f32,
    lamp_position: Vec2,
    show_wireframe: bool,
}

#[derive(Component)]
struct Door;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(LumenPlugin)
        .insert_resource(Preview {
            use_point_light: false,
            day_fraction: 0.35,
            lamp_position: vec2(0.8, 0.0),
            show_wireframe: false,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, controls)
        .add_systems(
            PostUpdate,
            draw.after(LumenPostUpdateSet::SyncCasters).after(CameraUpdateSystems),
        )
        .run();
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<ColorMaterial>>) {
    // Show a fixed twelve-metre vertical span.
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    // Use a single mesh for the lamp, shadows and occluder footprints.
    commands.spawn((
        Mesh2d(meshes.add(Mesh::new(PrimitiveTopology::TriangleList, default()))),
        MeshMaterial2d(materials.add(ColorMaterial::default())),
    ));

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(14),
            padding: UiRect::axes(px(16), px(10)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.06, 0.11, 0.18)),
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
    ));

    // The left wall extends above the lamp.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(vec2(0.55, 3.2)), 2.8, ShadowMobility::Static),
        Transform::from_xyz(-2.6, 0.0, 0.0),
    ));

    // The right wall is short enough for light to reach the floor behind it.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(vec2(1.0, 2.0)), 1.0, ShadowMobility::Static),
        Transform::from_xyz(2.5, 0.0, 0.0),
    ));

    commands.spawn((
        Door,
        ShadowCaster::new(OccluderShape::Rect(vec2(2.2, 0.38)), 2.0, ShadowMobility::Dynamic),
        Transform::from_xyz(0.0, -2.5, 0.0).with_rotation(Quat::from_rotation_z(0.45)),
    ));

    // Light from the lamp passes under both suspended shapes.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Ellipse(vec2(2.0, 1.3)), 3.6, ShadowMobility::Stationary).with_base_height(2.2),
        Transform::from_xyz(-2.25, 3.4, 0.0),
    ));

    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(vec2(2.0, 1.0)), 2.8, ShadowMobility::Static).with_base_height(2.5),
        Transform::from_xyz(3.5, 3.0, 0.0),
    ));
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut preview: ResMut<Preview>,
    mut door_transform: Single<&mut Transform, With<Door>>,
    mut sky: ResMut<Lighting>,
    settings: Res<LightingSettings>,
) {
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, KeyD, KeyR, KeyT, Space};

    if keys.just_pressed(Space) {
        preview.use_point_light = !preview.use_point_light;
    }

    if keys.just_pressed(KeyT) {
        preview.show_wireframe = !preview.show_wireframe;
    }

    if keys.just_pressed(KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    let delta_seconds = time.delta_secs();

    if keys.pressed(KeyR) {
        door_transform.rotate_z(delta_seconds);
    }

    let axis = |positive_key, negative_key| f32::from(keys.pressed(positive_key)) - f32::from(keys.pressed(negative_key));
    let horizontal_input = axis(ArrowRight, ArrowLeft);

    if preview.use_point_light {
        let vertical_input = axis(ArrowUp, ArrowDown);
        preview.lamp_position += vec2(horizontal_input, vertical_input) * delta_seconds * 3.0;
        preview.lamp_position = preview.lamp_position.clamp(vec2(-5.0, -4.5), vec2(5.0, 4.5));
    } else {
        preview.day_fraction = (horizontal_input * delta_seconds)
            .mul_add(0.12, preview.day_fraction)
            .clamp(0.26, 0.74);
        sky.set_time(preview.day_fraction, &settings);
    }
}

#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
fn draw(
    preview: Res<Preview>,
    sky: Res<Lighting>,
    shadow_index: Res<ShadowIndex>,
    camera: Single<&Projection, With<Camera2d>>,
    mut active_casters: Local<EntityHashSet>,
    mut shadows: Local<ShadowMesh>,
    mesh_handle: Single<&Mesh2d>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut background: ResMut<ClearColor>,
    mut gizmos: Gizmos,
    mut readout: Single<&mut Text>,
) {
    let shadow_color = Color::srgb(0.13, 0.21, 0.30);
    let floor_color = Color::srgb(0.90, 0.88, 0.80);
    background.0 = if preview.use_point_light { shadow_color } else { floor_color };

    let lamp = PointLight {
        height: 2.0,
        radius: 5.2,
        ..default()
    };

    let mut vertex_positions = Vec::new();
    let mut vertex_colors = Vec::new();

    // Append a coloured triangle to the preview mesh.
    let mut append_triangle = |triangle: [Vec2; 3], depth: f32, color: Color| {
        vertex_positions.extend(triangle.map(|vertex| vertex.extend(depth).to_array()));
        vertex_colors.extend([color.to_linear().to_f32_array(); 3]);
    };

    // Draw the point light's circular area of influence.
    if preview.use_point_light {
        let rim_vertex = |segment: u16| preview.lamp_position + lamp.radius * Vec2::from_angle(TAU * f32::from(segment) / 96.0);
        for segment in 0..96 {
            append_triangle(
                [preview.lamp_position, rim_vertex(segment), rim_vertex(segment + 1)],
                0.0,
                Color::srgb(1.0, 0.83, 0.47),
            );
        }

        gizmos.circle_2d(preview.lamp_position, 0.16, Color::WHITE);
        gizmos.circle_2d(preview.lamp_position, 0.10, shadow_color);
    }

    // The preview camera is fixed at the origin with no rotation.
    let Projection::Orthographic(projection) = &**camera else {
        return;
    };
    let view_bounds = projection.area;

    shadows.clear();
    active_casters.clear();

    if sky.enabled && sky.static_shadows {
        if preview.use_point_light {
            shadow_index.visit_point(
                &lamp,
                preview.lamp_position,
                sky.dynamic_shadows,
                |caster_entity, footprint| {
                    active_casters.insert(caster_entity);
                    shadows.point(footprint, &lamp, preview.lamp_position);
                },
            );
        } else {
            let sun = &sky.directional_light;
            let shadow_limit = sky.max_shadow_length;

            shadow_index.visit_directional(
                sun,
                view_bounds,
                shadow_limit,
                sky.dynamic_shadows,
                |caster_entity, footprint| {
                    active_casters.insert(caster_entity);
                    shadows.directional(footprint, sun, shadow_limit);
                },
            );
        }
    }

    // Draw the projected shadow triangles.
    for &[vertex_a, vertex_b, vertex_c] in &shadows.triangles {
        append_triangle([vertex_a, vertex_b, vertex_c], 1.0, shadow_color);

        if preview.show_wireframe {
            gizmos.linestrip_2d([vertex_a, vertex_b, vertex_c, vertex_a], Color::srgb(0.24, 0.96, 0.92));
        }
    }

    // Draw the occluders over their shadows.
    shadow_index.visit_rect(view_bounds, |caster_entity, footprint| {
        let color = if active_casters.contains(&caster_entity) {
            Color::srgb(0.94, 0.37, 0.19)
        } else {
            Color::srgb(0.54, 0.64, 0.70)
        };

        let vertices = footprint.vertices();
        for edge in vertices[1..].windows(2) {
            append_triangle([vertices[0], edge[0], edge[1]], 2.0, color);
        }

        gizmos.linestrip_2d(vertices.iter().copied().chain([vertices[0]]), Color::srgb(0.33, 0.14, 0.13));
    });

    // Update the Bevy mesh.
    let mut mesh = meshes.get_mut(&mesh_handle.0).unwrap();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertex_positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vertex_colors);

    // Draw a reference grid at one-metre intervals.
    for grid_line in -12_i16..=12 {
        let coordinate = f32::from(grid_line);
        let grid_color = Color::srgba(0.05, 0.12, 0.17, 0.12);
        gizmos.line_2d(vec2(coordinate, -6.0), vec2(coordinate, 6.0), grid_color);
        gizmos.line_2d(vec2(-12.0, coordinate), vec2(12.0, coordinate), grid_color);
    }

    // Update the diagnostic display.
    let light_label = if preview.use_point_light {
        String::from("POINT / 2 m")
    } else {
        format!("SUN / {:.2}", preview.day_fraction)
    };

    **readout = Text::new(format!(
        "{light_label}   |   {}/{} candidates   {} rebuilt   {} triangles\nSpace light   Arrows move   R rotate   D dynamic   T mesh",
        active_casters.len(),
        shadow_index.len(),
        shadow_index.rebuilt(),
        shadows.triangles.len()
    ));
}
