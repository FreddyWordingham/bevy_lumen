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
    point: bool,
    day: f32,
    pos: Vec2,
    wire: bool,
}

#[derive(Component)]
struct Door;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(LumenPlugin)
        .insert_resource(Preview {
            point: false,
            day: 0.35,
            pos: vec2(0.8, 0.0),
            wire: false,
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
    // Use metres as world units.
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },
            ..OrthographicProjection::default_2d()
        }),
    ));

    // A single mesh containing all our coloured triangles.
    commands.spawn((
        Mesh2d(meshes.add(Mesh::new(PrimitiveTopology::TriangleList, default()))),
        MeshMaterial2d(materials.add(ColorMaterial::default())),
    ));

    // Diagnostic information.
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

    // A wall taller than the point light.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(vec2(0.55, 3.2)), 2.8, ShadowMobility::Static),
        Transform::from_xyz(-2.6, 0.0, 0.0),
    ));

    // A wall shorter than the point light.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(vec2(1.0, 2.0)), 1.0, ShadowMobility::Static),
        Transform::from_xyz(2.5, 0.0, 0.0),
    ));

    // A rotating door.
    commands.spawn((
        Door,
        ShadowCaster::new(OccluderShape::Rect(vec2(2.2, 0.38)), 2.0, ShadowMobility::Dynamic),
        Transform::from_xyz(0.0, -2.5, 0.0).with_rotation(Quat::from_rotation_z(0.45)),
    ));

    // A canopy suspended above the point light.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Ellipse(vec2(2.0, 1.3)), 3.6, ShadowMobility::Stationary).with_base_height(2.2),
        Transform::from_xyz(-2.25, 3.4, 0.0),
    ));

    // A suspended rectangle.
    commands.spawn((
        ShadowCaster::new(OccluderShape::Rect(vec2(2.0, 1.0)), 2.8, ShadowMobility::Static).with_base_height(2.5),
        Transform::from_xyz(3.5, 3.0, 0.0),
    ));
}

#[allow(clippy::needless_pass_by_value)]
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut view: ResMut<Preview>,
    mut door: Single<&mut Transform, With<Door>>,
    mut sky: ResMut<Lighting>,
    settings: Res<LightingSettings>,
) {
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, KeyD, KeyR, KeyT, Space};

    if keys.just_pressed(Space) {
        view.point = !view.point;
    }

    if keys.just_pressed(KeyT) {
        view.wire = !view.wire;
    }

    if keys.just_pressed(KeyD) {
        sky.dynamic_shadows = !sky.dynamic_shadows;
    }

    let dt = time.delta_secs();

    if keys.pressed(KeyR) {
        door.rotate_z(dt);
    }

    let axis = |a, b| f32::from(keys.pressed(a)) - f32::from(keys.pressed(b));

    let dx = axis(ArrowRight, ArrowLeft);

    if view.point {
        let dy = axis(ArrowUp, ArrowDown);

        view.pos += vec2(dx, dy) * dt * 3.0;

        view.pos = view.pos.clamp(vec2(-5.0, -4.5), vec2(5.0, 4.5));
    } else {
        view.day = (dx * dt).mul_add(0.12, view.day).clamp(0.26, 0.74);

        sky.set_time(view.day, &settings);
    }
}

#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
fn draw(
    view: Res<Preview>,
    sky: Res<Lighting>,
    index: Res<ShadowIndex>,
    camera: Single<&Projection, With<Camera2d>>,
    mut active: Local<EntityHashSet>,
    mut shadows: Local<ShadowMesh>,
    handle: Single<&Mesh2d>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut clear: ResMut<ClearColor>,
    mut gizmos: Gizmos,
    mut text: Single<&mut Text>,
) {
    let dark = Color::srgb(0.13, 0.21, 0.30);
    let floor = Color::srgb(0.90, 0.88, 0.80);

    clear.0 = if view.point { dark } else { floor };

    let lamp = PointLight {
        height: 2.0,
        radius: 5.2,
        ..default()
    };

    let mut positions = Vec::new();
    let mut colors = Vec::new();

    // Append a coloured triangle to our display mesh.
    let mut fill = |tri: [Vec2; 3], z: f32, color: Color| {
        positions.extend(tri.map(|p| p.extend(z).to_array()));

        colors.extend([color.to_linear().to_f32_array(); 3]);
    };

    // Draw the point light's circular area of influence.
    if view.point {
        let rim = |i: u16| view.pos + lamp.radius * Vec2::from_angle(TAU * f32::from(i) / 96.0);

        for i in 0..96 {
            fill([view.pos, rim(i), rim(i + 1)], 0.0, Color::srgb(1.0, 0.83, 0.47));
        }

        gizmos.circle_2d(view.pos, 0.16, Color::WHITE);

        gizmos.circle_2d(view.pos, 0.10, dark);
    }

    // The preview camera is fixed at the origin with no rotation.
    let Projection::Orthographic(projection) = &**camera else {
        return;
    };
    let area = projection.area;
    shadows.clear();
    active.clear();

    if sky.enabled && sky.static_shadows {
        if view.point {
            index.visit_point(&lamp, view.pos, sky.dynamic_shadows, |id, fp| {
                active.insert(id);
                shadows.point(fp, &lamp, view.pos);
            });
        } else {
            let sun = &sky.directional_light;
            let cap = sky.max_shadow_length;
            index.visit_directional(sun, area, cap, sky.dynamic_shadows, |id, fp| {
                active.insert(id);
                shadows.directional(fp, sun, cap);
            });
        }
    }

    // Draw the projected shadow triangles.
    for &[a, b, c] in &shadows.triangles {
        fill([a, b, c], 1.0, dark);

        if view.wire {
            gizmos.linestrip_2d([a, b, c, a], Color::srgb(0.24, 0.96, 0.92));
        }
    }

    // Draw the occluders over their shadows.
    index.visit_rect(area, |id, fp| {
        let color = if active.contains(&id) {
            Color::srgb(0.94, 0.37, 0.19)
        } else {
            Color::srgb(0.54, 0.64, 0.70)
        };
        let p = fp.vertices();

        for edge in p[1..].windows(2) {
            fill([p[0], edge[0], edge[1]], 2.0, color);
        }

        gizmos.linestrip_2d(p.iter().copied().chain([p[0]]), Color::srgb(0.33, 0.14, 0.13));
    });

    // Update the Bevy mesh.
    let mut mesh = meshes.get_mut(&handle.0).unwrap();

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);

    // One-metre reference grid.
    for i in -12_i16..=12 {
        let n = f32::from(i);

        let ink = Color::srgba(0.05, 0.12, 0.17, 0.12);

        gizmos.line_2d(vec2(n, -6.0), vec2(n, 6.0), ink);

        gizmos.line_2d(vec2(-12.0, n), vec2(12.0, n), ink);
    }

    // Update the diagnostic display.
    let mode = if view.point {
        String::from("POINT / 2 m")
    } else {
        format!("SUN / {:.2}", view.day)
    };

    **text = Text::new(format!(
        "{mode}   |   {}/{} candidates   {} rebuilt   {} triangles\nSpace light   Arrows move   R rotate   D dynamic   T mesh",
        active.len(),
        index.len(),
        index.rebuilt(),
        shadows.triangles.len()
    ));
}
