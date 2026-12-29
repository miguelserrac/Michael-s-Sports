//! Público de las gradas: crece con el rango de quien juega y se anima con las buenas jugadas.

use bevy::prelude::*;

/// Lo que siente el público, de 0 (tranquilo) a 1 (en pie). Se calma solo.
#[derive(Resource, Default)]
pub struct Mood(pub f32);

impl Mood {
    /// Una buena jugada levanta a la gente.
    pub fn cheer(&mut self, how: f32) {
        self.0 = (self.0 + how).clamp(0.0, 1.0);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Mood>().add_systems(Update, |time: Res<Time>, mut m: ResMut<Mood>| {
        if m.0 > 0.0 {
            m.0 = (m.0 - time.delta_secs() * 0.25).max(0.0);
        }
    });
}
