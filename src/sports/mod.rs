//! Los quince deportes. Cada uno vive en su carpeta y se presenta con un `SportDef`.

pub mod bowling;
pub mod tennis;
pub mod table_tennis;
pub mod archery;
pub mod fencing;
pub mod golf;
pub mod disc;
pub mod basketball;
pub mod baseball;
pub mod boxing;
pub mod canoe;
pub mod wakeboard;
pub mod water_scooter;
pub mod cycling;
pub mod air;

use bevy::prelude::*;

use crate::catalog::SportDef;

/// En el orden de `Sport`.
pub static ALL: [&SportDef; 15] = [
    &bowling::SPORT,
    &tennis::SPORT,
    &table_tennis::SPORT,
    &archery::SPORT,
    &fencing::SPORT,
    &golf::SPORT,
    &disc::SPORT,
    &basketball::SPORT,
    &baseball::SPORT,
    &boxing::SPORT,
    &canoe::SPORT,
    &wakeboard::SPORT,
    &water_scooter::SPORT,
    &cycling::SPORT,
    &air::SPORT,
];

pub fn plugin(app: &mut App) {
    for s in ALL {
        (s.plugin)(app);
    }
}

#[cfg(test)]
pub mod trial;
