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
    pub(crate) fn new(w: &mut World) -> Self {
        // ------------------------------------------------
        // Camera
        // ------------------------------------------------

        let camera = w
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

        let sprite = |size| Sprite::from_color(Color::srgb(0.83, 0.86, 0.91), size);

        // ------------------------------------------------
        // 20 columns by 15 rows
        // ------------------------------------------------

        for i in 0..300_u16 {
            let x = f32::from(i % 20).mul_add(8.0, -76.0);

            let y = f32::from(i / 20).mul_add(6.0, -42.0);

            let at = |dx, dy, z| Transform::from_xyz(x + dx, y + dy, z);

            // Floor.
            w.spawn((
                Sprite::from_color(Color::srgb(0.52, 0.61, 0.70), vec2(7.85, 5.85)),
                at(0., 0., 0.),
            ));

            // Roof.
            w.spawn((Roof::new(OccluderShape::Rect(vec2(3., 4.))), at(1.5, 0., 0.)));

            // Static wall.
            let wall = vec2(3.0, 0.25);

            w.spawn((
                sprite(wall),
                at(0., 2., 1.),
                ShadowCaster::new(OccluderShape::Rect(wall), 3.0, ShadowMobility::Static),
            ));

            // Dynamic door.
            let door = vec2(0.25, 1.8);

            let id = w
                .spawn((
                    sprite(door),
                    at(0., 0., 1.),
                    ShadowCaster::new(OccluderShape::Rect(door), 3.0, ShadowMobility::Dynamic),
                ))
                .id();

            doors.push(id);
            receivers.push(id);

            // Three additional receiving sprites.
            for dy in [-1., 0., 1.] {
                receivers.push(w.spawn((sprite(Vec2::splat(0.52)), at(1.1, dy, 1.))).id());
            }

            // Four potential point light positions.
            for (dx, dy) in [(-1.2, 0.), (1.7, 0.), (-0.7, 1.1), (0.7, -1.1)] {
                lamps.push(w.spawn(at(dx, dy, 0.5)).id());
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
    pub(crate) fn select(&self, w: &mut World, case: Case) {
        // ------------------------------------------------
        // Environmental lighting
        // ------------------------------------------------

        let mut sky = Lighting::at_time(if case == Day { 0.38 } else { 0.0 }, &default());

        sky.enabled = case != Off;

        sky.point_light_scale = if case == Day { 0.0 } else { 1.0 };

        w.insert_resource(sky);

        // ------------------------------------------------
        // Shadow atlas
        // ------------------------------------------------

        w.entity_mut(self.camera).insert(ShadowAtlasSettings {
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

        // ------------------------------------------------
        // Reset door positions
        // ------------------------------------------------

        for &id in &self.doors {
            w.get_mut::<Transform>(id).unwrap().rotation = Quat::IDENTITY;
        }

        // ------------------------------------------------
        // Enable or disable shadow receivers
        // ------------------------------------------------

        for &id in &self.receivers {
            if case.receivers() {
                w.entity_mut(id).insert(ShadowReceiver::Surface);
            } else {
                w.entity_mut(id).remove::<ShadowReceiver>();
            }
        }

        // ------------------------------------------------
        // Configure point lights
        // ------------------------------------------------

        for (i, &id) in self.lamps.iter().enumerate() {
            if case.lights() == 1200 || i % 4 == 0 {
                let radius = if matches!(case, Dense | DenseBare) { 9.0 } else { 3.2 };

                w.entity_mut(id)
                    .insert(PointLight::new(radius, LinearRgba::rgb(1., 0.48, 0.14)));
            } else {
                w.entity_mut(id).remove::<PointLight>();
            }
        }
    }

    /// Rotate only the doors required by this scenario.
    pub(crate) fn animate(&self, w: &mut World, case: Case, angle: f32) {
        for &id in &self.doors[..case.moving()] {
            w.get_mut::<Transform>(id).unwrap().rotation = Quat::from_rotation_z(angle);
        }
    }
}
