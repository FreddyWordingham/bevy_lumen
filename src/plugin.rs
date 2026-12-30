use bevy::prelude::*;

use crate::{Lighting, LightingSettings};

pub struct LumenPlugin;

impl Plugin for LumenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightingSettings>();

        if !app.world().contains_resource::<Lighting>() {
            let settings = app.world().resource::<LightingSettings>();
            let lighting = Lighting::at_time(0.5, settings);
            app.insert_resource(lighting);
        }
    }
}
