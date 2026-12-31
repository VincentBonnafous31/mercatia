//! View-dependent detail and limits for CPU object preparation.
use crate::{
    camera::Camera,
    draping::DrapeOptions,
    error::{Error, Result},
    scene::{Object, Scene},
};
use glam::DVec3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LodBudget {
    moving: usize,
    stationary: usize,
}

impl LodBudget {
    /// Bounds the total render vertices, including subdivision, in each state.
    pub fn new(moving: usize, stationary: usize) -> Result<Self> {
        if moving < 3 || stationary < moving || stationary > u32::MAX as usize {
            return Err(Error::InvalidData("invalid object detail budget".into()));
        }
        Ok(Self { moving, stationary })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detail {
    metres_per_pixel: f64,
    active: bool,
    vertices: usize,
    projected: bool,
}

impl Detail {
    pub(crate) fn projected(self) -> bool {
        self.projected
    }

    pub fn vertex_limit(self) -> usize {
        self.vertices
    }

    pub fn options(self, local: bool) -> DrapeOptions {
        let scale = self.metres_per_pixel * if self.active && !local { 4.0 } else { 1.0 };
        let error = (scale * 0.25).clamp(0.01, 1_000.0);
        let edge_limit = if self.projected {
            (8.0 * crate::geodesy::SEMI_MINOR * error)
                .sqrt()
                .clamp(1_024.0, 100_000.0)
        } else {
            1_024.0
        };
        DrapeOptions {
            // WGS84 chord sag at a 1 km edge is about 2 cm.
            max_edge_m: (scale
                * if self.projected && scale < 16.0 {
                    32.0
                } else {
                    8.0
                })
            .clamp(10.0, edge_limit),
            max_error_m: error,
            max_depth: 16,
            max_vertices: self.vertices,
        }
    }

    pub(crate) fn line_width(self) -> f64 {
        (self.metres_per_pixel * 2.0).max(20.0)
    }
}

/// Retains the current power-of-two bucket inside a 10% margin during motion.
pub struct DetailSelector {
    budget: LodBudget,
    bucket: Option<f64>,
    projected: bool,
}

impl DetailSelector {
    pub fn new(budget: LodBudget) -> Self {
        Self {
            budget,
            bucket: None,
            projected: false,
        }
    }

    pub(crate) fn set_projected(&mut self, projected: bool) {
        self.projected = projected;
    }

    pub fn select(&mut self, camera: &Camera, active: bool) -> Detail {
        let pixel = scale(camera);
        let bucket = self
            .bucket
            .filter(|bucket| active && pixel >= bucket * 0.9 && pixel < bucket * 2.2)
            .unwrap_or_else(|| bucket(pixel));
        self.bucket = Some(bucket);
        Detail {
            metres_per_pixel: bucket,
            active,
            projected: self.projected,
            vertices: if active {
                self.budget.moving
            } else {
                self.budget.stationary
            },
        }
    }
}

fn scale(camera: &Camera) -> f64 {
    (2.0 * camera.distance() * camera.projection().tangent()
        / f64::from(camera.viewport().size()[1]))
    .max(0.001)
}

fn bucket(scale: f64) -> f64 {
    2.0_f64.powf(scale.log2().floor())
}

pub(crate) fn standard_detail(camera: &Camera) -> Detail {
    Detail {
        metres_per_pixel: bucket(scale(camera)),
        active: false,
        vertices: 1_000_000,
        projected: false,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ObjectCounts {
    pub objects: usize,
    pub vertices: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FieldCounts {
    pub source: ObjectCounts,
    pub in_field: ObjectCounts,
}

/// An ellipsoid reference position and normal cached for per-frame counts.
#[derive(Clone, Copy)]
pub struct ReferenceCenter {
    position: DVec3,
    normal: DVec3,
}

impl From<crate::geodesy::Geodetic> for ReferenceCenter {
    fn from(point: crate::geodesy::Geodetic) -> Self {
        Self {
            position: point.to_ecef(),
            normal: point.basis()[2],
        }
    }
}

pub fn count_reference_centers(camera: &Camera, centers: &[ReferenceCenter]) -> u64 {
    let field = Field::new(camera);
    centers
        .iter()
        .filter(|center| field.contains_reference(center.position, center.normal))
        .count() as u64
}

/// Counts source objects and vertices independently of the rendering budget.
/// A reference center is in the field when its surface normal faces the camera
/// and it projects into the physical viewport.
pub fn field_counts(scene: &Scene, camera: &Camera) -> FieldCounts {
    let view = Field::new(camera);
    let mut counts = FieldCounts::default();
    for object in scene.objects() {
        let vertices = object.geometry().vertex_count();
        counts.source.objects += 1;
        counts.source.vertices += vertices;
        if view.contains_center(object) {
            counts.in_field.objects += 1;
            counts.in_field.vertices += vertices;
        }
    }
    counts
}

pub(crate) struct Field {
    eye: DVec3,
    frame: [DVec3; 3],
    tangent_x: f64,
    tangent_y: f64,
    near: f64,
    far: f64,
}

impl Field {
    pub(crate) fn new(camera: &Camera) -> Self {
        let projection = camera.projection();
        Self {
            eye: camera.eye(),
            frame: camera.frame(),
            tangent_x: projection.tangent() * camera.viewport().aspect(),
            tangent_y: projection.tangent(),
            near: projection.near(),
            far: projection.far(),
        }
    }

    fn contains_center(&self, object: &Object) -> bool {
        let bounds = object.bounds();
        self.contains_reference(bounds.surface_center, bounds.normal)
    }

    fn contains_reference(&self, position: DVec3, normal: DVec3) -> bool {
        (self.eye - position).dot(normal) > 0.0 && self.frustum(position, 0.0)
    }

    pub(crate) fn intersects(&self, object: &Object) -> bool {
        let bounds = object.bounds();
        let radius = bounds.radius + 10_000.0;
        (self.eye - bounds.center).dot(bounds.normal) >= -2.0 * radius
            && self.frustum(bounds.center, radius)
    }

    pub(crate) fn priority(&self, object: &Object) -> f64 {
        let delta = object.bounds().surface_center - self.eye;
        1.0 - delta.normalize_or_zero().dot(self.frame[2])
    }

    pub(crate) fn frustum(&self, center: DVec3, radius: f64) -> bool {
        let delta = center - self.eye;
        let [right, up, forward] = self.frame;
        let depth = delta.dot(forward);
        depth + radius >= self.near
            && depth - radius <= self.far
            && delta.dot(right).abs() - depth * self.tangent_x <= radius * self.tangent_x.hypot(1.0)
            && delta.dot(up).abs() - depth * self.tangent_y <= radius * self.tangent_y.hypot(1.0)
    }
}
