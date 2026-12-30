//! Geographic interaction results stamped with scene and view generations.
use crate::{
    commands::{Generation, PickState, apply_pick},
    error::Result,
    geodesy::Geodetic,
    scene::{ObjectId, Scene},
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickCoverage {
    Available,
    NoIntersection,
    Missing,
}
#[derive(Debug, Clone)]
pub struct PickResult {
    pub generation: Generation,
    pub object: Option<ObjectId>,
    pub position: Option<Geodetic>,
    pub coverage: PickCoverage,
}
impl PickResult {
    /// Publishes hover or click independently; stale results leave the scene unchanged.
    pub fn apply(&self, scene: &mut Scene, view: u64, select: bool) -> Result<()> {
        apply_pick(
            scene,
            view,
            PickState {
                generation: self.generation,
                object: self.object,
            },
            select,
        )
    }
}
