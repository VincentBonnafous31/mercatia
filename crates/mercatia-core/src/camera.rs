//! Orbit camera. Angles are degrees, distances metres, pixels physical.
use crate::{
    error::{Error, Result},
    geodesy::Geodetic,
};
use glam::DVec3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    width: u32,
    height: u32,
}
impl Viewport {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 || width > 32768 || height > 32768 {
            return Err(Error::InvalidCamera(
                "viewport dimensions outside 1..=32768",
            ));
        }
        Ok(Self { width, height })
    }
    pub fn size(self) -> [u32; 2] {
        [self.width, self.height]
    }
    pub fn aspect(self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    fov: f64,
    near: f64,
    far: f64,
}
impl Projection {
    /// Vertical field of view in degrees; positive ordered clipping distances.
    pub fn new(fov: f64, near: f64, far: f64) -> Result<Self> {
        if !fov.is_finite()
            || !(0.0..180.0).contains(&fov)
            || fov == 0.0
            || !near.is_finite()
            || !far.is_finite()
            || near <= 0.0
            || far <= near
        {
            return Err(Error::InvalidCamera("invalid perspective volume"));
        }
        Ok(Self { fov, near, far })
    }
    pub fn tangent(self) -> f64 {
        (self.fov.to_radians() / 2.0).tan()
    }
    pub fn near(self) -> f64 {
        self.near
    }
    pub fn far(self) -> f64 {
        self.far
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Ray {
    pub origin: DVec3,
    pub direction: DVec3,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    target: Geodetic,
    distance: f64,
    heading: f64,
    tilt: f64,
    viewport: Viewport,
    projection: Projection,
    generation: u64,
}
impl Camera {
    /// Tilt is 0 (nadir) to 85 degrees. Heading is clockwise from north.
    pub fn new(
        target: Geodetic,
        distance: f64,
        heading: f64,
        tilt: f64,
        viewport: Viewport,
        projection: Projection,
    ) -> Result<Self> {
        if !distance.is_finite()
            || !(1.0..=50_000_000.0).contains(&distance)
            || !heading.is_finite()
            || !tilt.is_finite()
            || !(0.0..=85.0).contains(&tilt)
        {
            return Err(Error::InvalidCamera("invalid orbit parameters"));
        }
        Ok(Self {
            target,
            distance,
            heading: heading.rem_euclid(360.0),
            tilt,
            viewport,
            projection,
            generation: 0,
        })
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn viewport(&self) -> Viewport {
        self.viewport
    }
    pub fn projection(&self) -> Projection {
        self.projection
    }
    pub fn target(&self) -> Geodetic {
        self.target
    }
    pub fn distance(&self) -> f64 {
        self.distance
    }
    /// Right, up, forward basis, with forward pointing into the scene.
    pub fn frame(&self) -> [DVec3; 3] {
        let [east, north, normal] = self.target.basis();
        let (sh, ch) = self.heading.to_radians().sin_cos();
        let (st, ct) = self.tilt.to_radians().sin_cos();
        let right = east * ch - north * sh;
        let horizontal = north * ch + east * sh;
        let forward = -normal * ct + horizontal * st;
        let up = right.cross(forward);
        [right, up, forward]
    }
    pub fn eye(&self) -> DVec3 {
        self.target.to_ecef() - self.frame()[2] * self.distance
    }
    /// Pixel positions use the continuous top-left pixel-edge convention.
    pub fn ray(&self, pixel: [f64; 2]) -> Result<Ray> {
        if !pixel.into_iter().all(f64::is_finite) {
            return Err(Error::InvalidCamera("nonfinite pointer"));
        }
        let [r, u, f] = self.frame();
        let [w, h] = self.viewport.size().map(f64::from);
        let t = self.projection.tangent();
        let direction = (f
            + r * ((2.0 * pixel[0] / w - 1.0) * t * self.viewport.aspect())
            + u * ((1.0 - 2.0 * pixel[1] / h) * t))
            .normalize();
        if !direction.is_finite() {
            return Err(Error::InvalidCamera("pointer overflow"));
        }
        Ok(Ray {
            origin: self.eye(),
            direction,
        })
    }
    /// Returns physical pixels inside the clipping volume, without occlusion.
    pub fn project(&self, point: DVec3) -> Option<[f64; 2]> {
        let delta = point - self.eye();
        let [r, u, f] = self.frame();
        let z = delta.dot(f);
        if !delta.is_finite() || z < self.projection.near || z > self.projection.far {
            return None;
        }
        let t = self.projection.tangent();
        let x = delta.dot(r) / (z * t * self.viewport.aspect());
        let y = delta.dot(u) / (z * t);
        if x.abs() > 1.0 || y.abs() > 1.0 {
            return None;
        }
        let [w, h] = self.viewport.size().map(f64::from);
        Some([(x + 1.0) * w / 2.0, (1.0 - y) * h / 2.0])
    }
    /// Applies a bounded navigation update atomically. Zoom is a positive factor.
    pub fn navigate(&mut self, longitude: f64, latitude: f64, zoom: f64, tilt: f64) -> Result<()> {
        if ![longitude, latitude, zoom, tilt]
            .into_iter()
            .all(f64::is_finite)
            || zoom <= 0.0
        {
            return Err(Error::InvalidCamera("invalid navigation delta"));
        }
        let target = Geodetic::new(
            self.target.longitude() + longitude,
            (self.target.latitude() + latitude).clamp(-90.0, 90.0),
            self.target.height(),
        )?;
        let mut next = Self::new(
            target,
            (self.distance * zoom).clamp(1.0, 50_000_000.0),
            self.heading,
            (self.tilt + tilt).clamp(0.0, 85.0),
            self.viewport,
            self.projection,
        )?;
        next.generation = self.next_generation()?;
        *self = next;
        Ok(())
    }
    fn next_generation(&self) -> Result<u64> {
        self.generation
            .checked_add(1)
            .ok_or(Error::InvalidCamera("generation exhausted"))
    }
    pub fn resize(&mut self, viewport: Viewport) -> Result<()> {
        if self.viewport != viewport {
            let generation = self.next_generation()?;
            self.viewport = viewport;
            self.generation = generation;
        }
        Ok(())
    }
    /// Replaces the pose while preserving the receiving view's generation sequence.
    pub fn reset(&mut self, initial: &Self) -> Result<()> {
        let generation = self.next_generation()?;
        let viewport = self.viewport;
        *self = initial.clone();
        self.generation = generation;
        self.viewport = viewport;
        Ok(())
    }
}
