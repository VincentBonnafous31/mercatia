//! WGS84 geodetic degrees and ellipsoidal metres, ECEF metres in f64.
use crate::error::{Error, Result};
use glam::DVec3;

pub const SEMI_MAJOR: f64 = 6_378_137.0;
pub const FLATTENING: f64 = 1.0 / 298.257_223_563;
pub const SEMI_MINOR: f64 = SEMI_MAJOR * (1.0 - FLATTENING);
const E2: f64 = FLATTENING * (2.0 - FLATTENING);

/// A validated terrestrial or orbital position; longitude is in [-180, 180).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geodetic {
    longitude: f64,
    latitude: f64,
    height: f64,
}
impl Geodetic {
    /// Rejects nonfinite values, invalid latitude and heights below -100 km
    /// or above 100 million metres, outside the supported inverse domain.
    pub fn new(longitude: f64, latitude: f64, height: f64) -> Result<Self> {
        if !longitude.is_finite() || !latitude.is_finite() || !height.is_finite() {
            return Err(Error::InvalidCoordinate("nonfinite component"));
        }
        if !(-90.0..=90.0).contains(&latitude) {
            return Err(Error::InvalidCoordinate(
                "latitude outside [-90, 90] degrees",
            ));
        }
        if !(-100_000.0..=100_000_000.0).contains(&height) {
            return Err(Error::InvalidCoordinate("height outside supported domain"));
        }
        let longitude = (longitude.rem_euclid(360.0) + 180.0).rem_euclid(360.0) - 180.0;
        Ok(Self {
            longitude,
            latitude,
            height,
        })
    }
    pub fn longitude(self) -> f64 {
        self.longitude
    }
    pub fn latitude(self) -> f64 {
        self.latitude
    }
    pub fn height(self) -> f64 {
        self.height
    }
    pub fn with_height(self, height: f64) -> Result<Self> {
        Self::new(self.longitude, self.latitude, height)
    }
    pub fn to_ecef(self) -> DVec3 {
        let (sl, cl) = self.longitude.to_radians().sin_cos();
        let (sp, cp) = self.latitude.to_radians().sin_cos();
        let n = SEMI_MAJOR / (1.0 - E2 * sp * sp).sqrt();
        DVec3::new(
            (n + self.height) * cp * cl,
            (n + self.height) * cp * sl,
            (n * (1.0 - E2) + self.height) * sp,
        )
    }
    /// Inverse on the supported height domain. At a pole longitude is zero.
    pub fn from_ecef(p: DVec3) -> Result<Self> {
        if !p.is_finite() || p.length() < SEMI_MINOR - 100_001.0 {
            return Err(Error::InvalidCoordinate("ECEF outside supported domain"));
        }
        let horizontal = p.x.hypot(p.y);
        if horizontal < 1e-8 {
            return Self::new(0.0, 90.0_f64.copysign(p.z), p.z.abs() - SEMI_MINOR);
        }
        let mut latitude = p.z.atan2(horizontal * (1.0 - E2));
        for _ in 0..15 {
            let sin = latitude.sin();
            let n = SEMI_MAJOR / (1.0 - E2 * sin * sin).sqrt();
            let next = (p.z + E2 * n * sin).atan2(horizontal);
            if (next - latitude).abs() < 1e-15 {
                latitude = next;
                break;
            }
            latitude = next;
        }
        let (sin, cos) = latitude.sin_cos();
        // Projection onto the ellipsoid normal avoids cancellation near poles.
        let height = horizontal * cos + p.z * sin - SEMI_MAJOR * (1.0 - E2 * sin * sin).sqrt();
        Self::new(p.y.atan2(p.x).to_degrees(), latitude.to_degrees(), height)
    }
    /// Local east, north, up orthonormal basis, including at the poles.
    pub fn basis(self) -> [DVec3; 3] {
        let (sl, cl) = self.longitude.to_radians().sin_cos();
        let (sp, cp) = self.latitude.to_radians().sin_cos();
        [
            DVec3::new(-sl, cl, 0.0),
            DVec3::new(-sp * cl, -sp * sl, cp),
            DVec3::new(cp * cl, cp * sl, sp),
        ]
    }
}

/// Subtracts in f64 before conversion. Returns an error on overflow.
pub fn local_f32(point: DVec3, origin: DVec3) -> Result<[f32; 3]> {
    let v = (point - origin).as_vec3();
    if !v.is_finite() {
        return Err(Error::InvalidCoordinate("local f32 overflow"));
    }
    Ok(v.to_array())
}
