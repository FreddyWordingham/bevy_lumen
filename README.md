# bevy_lumen
Height-aware 2D lighting for Bevy, featuring dynamic shadows, directional sunlight, point lights, adaptive shadow atlases, day/night cycles, and gameplay illumination queries.

Rendering is built in. Add `LumenPlugin` after Bevy's `DefaultPlugins` and attach
`LumenCamera` to your `Camera2d`. The optional `visualizer` feature enables the
extra dependencies used by the interactive examples.

```sh
cargo run --features visualizer --example emissive
```

## Configure the day cycle

The game owns the clock. Pass fractional cycles to `Lighting::at_time` or
`Lighting::set_time`. Time wraps modulo one, so `-0.25`, `0.75` and `1.75` sample
the same sky. Defaults keep the original Earth-like lighting.

```rust
use std::f32::consts::PI;

use bevy::prelude::*;
use bevy_lumen::prelude::*;

let mut settings = LightingSettings::default();
settings.day_cycle = DayCycleSettings {
    sunrise: 0.2,
    sunset: 0.8,
    twilight: 0.05,
    daylight_fade: 0.1,
};
settings.directional_light.noon_azimuth = PI;
settings.directional_light.azimuth_sweep = -PI;
settings.directional_light.max_elevation = 45_f32.to_radians();
settings.ambient_light.night_outdoor = vec3(0.12, 0.04, 0.20);
settings.point_light.day_scale = 0.8;

assert!(settings.is_valid());
let mut sky = Lighting::at_time(0.17, &settings); // dawn, before direct sunlight
sky.set_time(0.5, &settings); // midday, sun in the west
```

Insert `LightingSettings` before adding `LumenPlugin`. The plugin samples at
`0.5` unless you supply a `Lighting` resource too. After changing the settings
or advancing the clock, call `lighting.set_time(time, &settings)` in your game
system. This preserves your shadow length cap and rendering switches.

| Field on `LightingSettings` | Type | What it controls |
| --- | --- | --- |
| `day_cycle` | `DayCycleSettings` | Sunrise, sunset and ambient transition lengths |
| `directional_light` | `DirectionalLightSettings` | Solar path, linear RGB radiance and intensity ramps |
| `ambient_light` | `AmbientLightSettings` | Indoor and outdoor linear RGB at night and in full daylight |
| `point_light` | `PointLightSettings` | Day and night intensity multipliers for all point lights |

### Timing and twilight

Sunset can occur earlier in the cycle than sunrise, for example `0.8 → 0.2`.
Equal times give permanent night. Use `0.0 → 1.0` for permanent midday.

Each transition duration is a fraction of the **whole cycle**. In the example,
ambient light begins rising at `0.15`, the sun rises at `0.2`, and full ambient
light arrives at `0.3`. The transition reverses from `0.7` to `0.85`, with
sunset at `0.8`. Twilight affects ambient light and the point light multiplier.
Direct light needs a positive solar elevation.

Transitions stop at the midpoint of short days or nights to prevent overlap.
Set `twilight` and `daylight_fade` to zero for an immediate switch.

### Sun path

Angles are radians, measured counterclockwise from +X (east) towards the light.
At sunrise the azimuth is `noon_azimuth - azimuth_sweep / 2`. At sunset it is
`noon_azimuth + azimuth_sweep / 2`. A negative sweep reverses travel. Zero fixes
the compass direction. Increasing `azimuth_curve` concentrates rotation around noon.
`max_elevation` controls shadow length. `peak_color_at` and `full_intensity_at`
are fractions of that elevation, each in `(0, 1]`.

Check `settings.is_valid()` when reading configuration. Invalid profiles fall
back to the default profile. Non-finite clock inputs use `0.5`.

Run `cargo run --example clock` to compare the Earth, summer, winter, alien
and permanent darkness profiles. The example prints angles in degrees.
