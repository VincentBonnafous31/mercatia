//! Reusable wgpu rendering, independent of egui.
pub mod renderer;
pub use wgpu;
mod objects;
mod overlays;
pub mod readback;
pub mod resources;
