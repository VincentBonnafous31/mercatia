//! Translation from egui points into physical viewport pixels.
use mercatia_core::error::{Error, Result};

/// Coordinates remain relative to the viewport, including off-viewport positions.
pub fn physical_pointer(position: [f32; 2], origin: [f32; 2], scale: f32) -> Result<[f64; 2]> {
    if !position
        .into_iter()
        .chain(origin)
        .chain([scale])
        .all(f32::is_finite)
        || scale <= 0.0
    {
        return Err(Error::InvalidCamera("invalid logical coordinates or scale"));
    }
    let pixel = [
        (position[0] - origin[0]) * scale,
        (position[1] - origin[1]) * scale,
    ];
    if !pixel.into_iter().all(f32::is_finite) {
        return Err(Error::InvalidCamera("physical coordinate overflow"));
    }
    Ok(pixel.map(f64::from))
}
