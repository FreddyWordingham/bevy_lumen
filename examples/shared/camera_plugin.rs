use bevy::prelude::*;

pub(crate) struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (pan_camera, zoom_camera));
    }
}

fn pan_camera(keyboard: Res<ButtonInput<KeyCode>>, mut camera_q: Query<&mut Transform, With<Camera2d>>) {
    const PAN_SPEED: f32 = 1.0e-2;

    for mut transform in &mut camera_q {
        let mut direction = Vec3::ZERO;
        if keyboard.pressed(KeyCode::KeyW) {
            direction.y += 1.0;
        }
        if keyboard.pressed(KeyCode::KeyS) {
            direction.y -= 1.0;
        }
        if keyboard.pressed(KeyCode::KeyA) {
            direction.x -= 1.0;
        }
        if keyboard.pressed(KeyCode::KeyD) {
            direction.x += 1.0;
        }
        transform.translation += direction * PAN_SPEED;
    }
}

fn zoom_camera(keyboard: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut cameras: Query<&mut Projection, With<Camera2d>>) {
    const ZOOM_SPEED: f32 = 2.0;
    const MIN_SCALE: f32 = 0.1;
    const MAX_SCALE: f32 = 10.0;

    let mut zoom_direction = 0.0;

    if keyboard.pressed(KeyCode::KeyQ) {
        zoom_direction += 1.0;
    }

    if keyboard.pressed(KeyCode::KeyE) {
        zoom_direction -= 1.0;
    }

    if zoom_direction == 0.0 {
        return;
    }

    let zoom_factor = ZOOM_SPEED.powf(zoom_direction * time.delta_secs());

    for mut projection in &mut cameras {
        if let Projection::Orthographic(orthographic) = &mut *projection {
            orthographic.scale = (orthographic.scale * zoom_factor).clamp(MIN_SCALE, MAX_SCALE);
        }
    }
}
