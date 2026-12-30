//! Host commands and generation-checked interaction updates.
use crate::{
    camera::{Camera, Viewport},
    error::{Error, Result},
    scene::{ObjectId, Scene},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generation {
    pub scene: u64,
    pub view: u64,
}
#[derive(Debug, Clone, Copy)]
pub struct PickState {
    pub generation: Generation,
    pub object: Option<ObjectId>,
}
#[derive(Debug, Clone, Copy)]
pub enum CameraCommand {
    Navigate {
        longitude_degrees: f64,
        latitude_degrees: f64,
        zoom_factor: f64,
        tilt_degrees: f64,
    },
    Resize(Viewport),
}
impl CameraCommand {
    pub fn apply(self, camera: &mut Camera) -> Result<()> {
        match self {
            Self::Navigate {
                longitude_degrees,
                latitude_degrees,
                zoom_factor,
                tilt_degrees,
            } => camera.navigate(
                longitude_degrees,
                latitude_degrees,
                zoom_factor,
                tilt_degrees,
            ),
            Self::Resize(viewport) => camera.resize(viewport),
        }
    }
}
/// Rejects stale work before changing hover or selection.
pub fn apply_pick(scene: &mut Scene, view: u64, pick: PickState, select: bool) -> Result<()> {
    if pick.generation
        != (Generation {
            scene: scene.revision(),
            view,
        })
    {
        return Err(Error::StaleGeneration);
    }
    if select {
        scene.select(pick.object)
    } else {
        scene.hover(pick.object)
    }
}
