//! Define the scenes shared by the offscreen renderer benchmark and the interactive preview.

use Case::{Adaptive, AllDoors, Bare, Cached, Day, Dense, DenseBare, Drop1200, Fallback1200, Fit1200, Off, OneDoor};
use bevy::{camera::ScalingMode, prelude::*};
use bevy_lumen::{PointLight, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    Off,
    Day,
    Bare,
    Cached,
    OneDoor,
    AllDoors,
    DenseBare,
    Dense,
    Adaptive,
    Drop1200,
    Fallback1200,
    Fit1200,
}

pub(crate) const CASES: [Case; 12] = [
    Off,
    Day,
    Bare,
    Cached,
    OneDoor,
    AllDoors,
    DenseBare,
    Dense,
    Adaptive,
    Drop1200,
    Fallback1200,
    Fit1200,
];

impl Case {
    pub(crate) const fn receivers(self) -> bool {
        !matches!(self, Bare | DenseBare)
    }

    pub(crate) const fn moving(self) -> usize {
        match self {
            OneDoor => 1,
            AllDoors => 300,
            _ => 0,
        }
    }

    pub(crate) const fn lights(self) -> usize {
        match self {
            Day => 0,
            Drop1200 | Fallback1200 | Fit1200 => 1200,
            _ => 300,
        }
    }
}

pub(crate) struct Scene {
    pub(crate) camera: Entity,
    doors: Vec<Entity>,
    receivers: Vec<Entity>,
    lamps: Vec<Entity>,
}

impl Scene {
    pub(crate) fn new(world: &mut World) -> Self {
        let camera = world
            .spawn((
                Camera2d,
                Msaa::Off,
                LumenCamera::default(),
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::AutoMin {
                        min_width: 160.0,
                        min_height: 90.0,
                    },
                    ..OrthographicProjection::default_2d()
                }),
            ))
            .id();

        let mut doors = Vec::new();
        let mut receivers = Vec::new();
        let mut lamps = Vec::new();

        let fixture_sprite = |size| Sprite::from_color(Color::srgb(0.83, 0.86, 0.91), size);

        // Arrange 300 rooms in 15 rows of 20.
        for room_index in 0..300_u16 {
            let room_x = f32::from(room_index % 20).mul_add(8.0, -76.0);
            let room_y = f32::from(room_index / 20).mul_add(6.0, -42.0);

            let room_transform = |offset_x, offset_y, depth| Transform::from_xyz(room_x + offset_x, room_y + offset_y, depth);

            world.spawn((
                Sprite::from_color(Color::srgb(0.52, 0.61, 0.70), vec2(7.85, 5.85)),
                room_transform(0., 0., 0.),
            ));

            world.spawn((Roof::new(OccluderShape::Rect(vec2(3., 4.))), room_transform(1.5, 0., 0.)));

            let wall_size = vec2(3.0, 0.25);
            world.spawn((
                fixture_sprite(wall_size),
                room_transform(0., 2., 1.),
                ShadowCaster::new(OccluderShape::Rect(wall_size), 3.0, ShadowMobility::Static),
            ));

            let door_size = vec2(0.25, 1.8);
            let door_entity = world
                .spawn((
                    fixture_sprite(door_size),
                    room_transform(0., 0., 1.),
                    ShadowCaster::new(OccluderShape::Rect(door_size), 3.0, ShadowMobility::Dynamic),
                ))
                .id();
            doors.push(door_entity);
            receivers.push(door_entity);

            // Each room has four receivers including its door.
            for offset_y in [-1., 0., 1.] {
                receivers.push(
                    world
                        .spawn((fixture_sprite(Vec2::splat(0.52)), room_transform(1.1, offset_y, 1.)))
                        .id(),
                );
            }

            // Reserve four lamp positions per room for the 1,200-light cases.
            for (offset_x, offset_y) in [(-1.2, 0.), (1.7, 0.), (-0.7, 1.1), (0.7, -1.1)] {
                lamps.push(world.spawn(room_transform(offset_x, offset_y, 0.5)).id());
            }
        }

        Self {
            camera,
            doors,
            receivers,
            lamps,
        }
    }

    /// Configure an existing scene for a benchmark case.
    pub(crate) fn select(&self, world: &mut World, case: Case) {
        let mut sky = Lighting::at_time(if case == Day { 0.38 } else { 0.0 }, &default());
        sky.enabled = case != Off;
        sky.point_light_scale = if case == Day { 0.0 } else { 1.0 };
        world.insert_resource(sky);

        // Only the largest atlas fits all 1,200 shadow tiles.
        world.entity_mut(self.camera).insert(ShadowAtlasSettings {
            atlas_size: if case == Fit1200 { 4096 } else { 2048 },
            overflow: if case == Fallback1200 {
                ShadowAtlasOverflow::DisableShadows
            } else {
                ShadowAtlasOverflow::DropLight
            },
            max_tile: if case == Adaptive { 1024 } else { 64 },
            texels_per_pixel: if case == Adaptive { 2.0 } else { 1.0 },
            ..default()
        });

        // Reset every door before animating the subset selected by this case.
        for &entity in &self.doors {
            world.get_mut::<Transform>(entity).unwrap().rotation = Quat::IDENTITY;
        }

        for &entity in &self.receivers {
            if case.receivers() {
                world.entity_mut(entity).insert(ShadowReceiver::Surface);
            } else {
                world.entity_mut(entity).remove::<ShadowReceiver>();
            }
        }

        // Most cases use only the first lamp in each room.
        for (lamp_index, &entity) in self.lamps.iter().enumerate() {
            if case.lights() == 1200 || lamp_index % 4 == 0 {
                let radius = if matches!(case, Dense | DenseBare) { 9.0 } else { 3.2 };
                world
                    .entity_mut(entity)
                    .insert(PointLight::new(radius, LinearRgba::rgb(1., 0.48, 0.14)));
            } else {
                world.entity_mut(entity).remove::<PointLight>();
            }
        }
    }

    /// Rotate only the doors required by this scenario.
    pub(crate) fn animate(&self, world: &mut World, case: Case, angle: f32) {
        for &entity in &self.doors[..case.moving()] {
            world.get_mut::<Transform>(entity).unwrap().rotation = Quat::from_rotation_z(angle);
        }
    }
}
