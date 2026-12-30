//! Adaptive CPU draping with explicit coverage and work limits.
use crate::{
    error::{Error, Result},
    geodesy::{Geodetic, local_f32},
    geometry::PolygonMesh,
    scene::ObjectId,
    tiles::{Coverage, Tile, TileData},
};
use glam::{DVec2, DVec3};
use std::sync::Arc;
/// Height provider in ellipsoidal metres. Missing data must return an error.
pub trait Surface {
    fn height(&self, point: Geodetic) -> Result<f64>;
    fn slope_bound(&self) -> Option<f64> {
        None
    }
    fn height_bounds(&self) -> (f64, f64) {
        (-100_000.0, 100_000.0)
    }
}
/// A read-only view over available local grids; finest usable coverage wins.
#[derive(Clone, Default)]
pub struct TileSurface {
    tiles: Vec<Arc<Tile>>,
    slope: Option<f64>,
    range: (f64, f64),
}
impl TileSurface {
    pub fn new(mut tiles: Vec<Arc<Tile>>) -> Self {
        tiles.retain(|t| matches!(t.data, TileData::Height(_)));
        tiles.sort_by_key(|t| std::cmp::Reverse(t.key.level));
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut slope = Some(0.0_f64);
        for tile in &tiles {
            let TileData::Height(values) = &tile.data else {
                continue;
            };
            if tile.width < 2
                || tile.height < 2
                || values.len() != tile.width as usize * tile.height as usize
            {
                slope = None;
                continue;
            }
            for &value in values.iter().filter(|v| v.is_finite()) {
                min = min.min(f64::from(value));
                max = max.max(f64::from(value));
            }
            let [w, s, e, n] = tile.bounds;
            let north_step =
                (n - s).to_radians() / f64::from(tile.height - 1) * crate::geodesy::SEMI_MINOR;
            let longitude_step =
                (e - w).to_radians() / f64::from(tile.width - 1) * crate::geodesy::SEMI_MINOR;
            if north_step <= 0.0 || longitude_step <= 0.0 {
                slope = None;
                continue;
            }
            let mut east_gradient = 0.0_f64;
            let mut north_gradient = 0.0_f64;
            for row in 0..tile.height {
                let latitude = n - (n - s) * f64::from(row) / f64::from(tile.height - 1);
                let east_step = longitude_step * latitude.to_radians().cos().abs();
                for col in 0..tile.width {
                    let i = (row * tile.width + col) as usize;
                    let value = values[i];
                    if col + 1 < tile.width && value.is_finite() && values[i + 1].is_finite() {
                        let delta = f64::from((values[i + 1] - value).abs());
                        if delta > 1e-6 && east_step < 1e-8 {
                            slope = None;
                        } else if east_step > 0.0 {
                            east_gradient = east_gradient.max(delta / east_step);
                        }
                    }
                    if row + 1 < tile.height
                        && value.is_finite()
                        && values[i + tile.width as usize].is_finite()
                    {
                        north_gradient = north_gradient.max(
                            f64::from((values[i + tile.width as usize] - value).abs()) / north_step,
                        );
                    }
                }
            }
            if let Some(bound) = slope.as_mut() {
                *bound = bound.max(2.0 * (east_gradient + north_gradient));
            }
        }
        if !min.is_finite() {
            min = 0.0;
            max = 0.0;
        }
        Self {
            tiles,
            slope,
            range: (min, max),
        }
    }
    pub fn tiles(&self) -> &[Arc<Tile>] {
        &self.tiles
    }
    pub fn sample(&self, point: Geodetic) -> Result<(f64, Coverage)> {
        let mut missed = None;
        for tile in &self.tiles {
            let lon = if point.longitude() == -180.0 && tile.bounds[0] >= 0.0 {
                180.0
            } else {
                point.longitude()
            };
            if lon < tile.bounds[0]
                || lon > tile.bounds[2]
                || point.latitude() < tile.bounds[1]
                || point.latitude() > tile.bounds[3]
            {
                continue;
            }
            if let Ok(height) = tile.sample(lon, point.latitude()) {
                let coverage = missed.map_or_else(
                    || tile.coverage.clone(),
                    |requested| Coverage::Fallback { requested },
                );
                return Ok((height, coverage));
            }
            if missed.is_none() {
                missed = Some(tile.key.clone());
            }
        }
        Err(Error::MissingCoverage)
    }
}
impl Surface for TileSurface {
    fn height(&self, point: Geodetic) -> Result<f64> {
        self.sample(point).map(|s| s.0)
    }
    fn slope_bound(&self) -> Option<f64> {
        self.slope
    }
    fn height_bounds(&self) -> (f64, f64) {
        self.range
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrapeOptions {
    /// Maximum chart edge length. Choose no larger than the source feature scale.
    pub max_edge_m: f64,
    /// Maximum tested midpoint/centroid departure in ECEF metres.
    pub max_error_m: f64,
    pub max_depth: u8,
    pub max_vertices: usize,
}
impl Default for DrapeOptions {
    fn default() -> Self {
        Self {
            max_edge_m: 100.0,
            max_error_m: 0.1,
            max_depth: 12,
            max_vertices: 1_000_000,
        }
    }
}
#[derive(Debug, Clone)]
pub struct DrapedMesh {
    pub id: ObjectId,
    pub origin: DVec3,
    pub positions: Vec<DVec3>,
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}
/// Subdivides already triangulated filled areas. Budget exhaustion never returns a silently coarse mesh.
pub fn drape(
    shape: &PolygonMesh,
    surface: &impl Surface,
    options: DrapeOptions,
) -> Result<DrapedMesh> {
    drape_with_detail(shape, surface, options, |_| {})
}

pub(crate) fn drape_with_detail(
    shape: &PolygonMesh,
    surface: &impl Surface,
    options: DrapeOptions,
    mut triangle_detail: impl FnMut(u8),
) -> Result<DrapedMesh> {
    if !options.max_edge_m.is_finite()
        || !options.max_error_m.is_finite()
        || options.max_edge_m <= 0.0
        || options.max_error_m <= 0.0
        || options.max_depth > 20
        || options.max_vertices < 3
        || options.max_vertices > u32::MAX as usize
    {
        return Err(Error::InvalidGeometry("invalid draping limits"));
    }
    let position = |p: DVec2| -> Result<DVec3> {
        let geo = shape.chart.unproject(p)?;
        geo.with_height(surface.height(geo)?).map(Geodetic::to_ecef)
    };
    let origin = shape.chart.unproject(DVec2::ZERO)?.to_ecef();
    let mut mesh = DrapedMesh {
        id: shape.id,
        origin,
        positions: vec![],
        vertices: vec![],
        indices: vec![],
    };
    for triangle in shape.indices.as_chunks::<3>().0.iter() {
        let points = [
            shape.vertices[triangle[0] as usize],
            shape.vertices[triangle[1] as usize],
            shape.vertices[triangle[2] as usize],
        ];
        let mut stack = vec![(points, 0_u8)];
        while let Some((p, depth)) = stack.pop() {
            let xyz = [position(p[0])?, position(p[1])?, position(p[2])?];
            let mid = [
                (p[0] + p[1]) * 0.5,
                (p[1] + p[2]) * 0.5,
                (p[2] + p[0]) * 0.5,
            ];
            let mut error =
                position((p[0] + p[1] + p[2]) / 3.0)?.distance((xyz[0] + xyz[1] + xyz[2]) / 3.0);
            let mut edge = 0.0_f64;
            for i in 0..3 {
                error = error.max(position(mid[i])?.distance((xyz[i] + xyz[(i + 1) % 3]) * 0.5));
                edge = edge.max(p[i].distance(p[(i + 1) % 3]));
            }
            if error > options.max_error_m || edge > options.max_edge_m {
                if depth >= options.max_depth {
                    return Err(Error::BudgetExceeded);
                }
                stack.extend([
                    ([p[0], mid[0], mid[2]], depth + 1),
                    ([mid[0], p[1], mid[1]], depth + 1),
                    ([mid[2], mid[1], p[2]], depth + 1),
                    ([mid[0], mid[1], mid[2]], depth + 1),
                ]);
                continue;
            }
            if mesh.vertices.len() + 3 > options.max_vertices {
                return Err(Error::BudgetExceeded);
            }
            let base = mesh.vertices.len() as u32;
            for point in xyz {
                mesh.positions.push(point);
                mesh.vertices.push(local_f32(point, origin)?);
            }
            mesh.indices.extend([base, base + 1, base + 2]);
            triangle_detail(depth);
        }
    }
    Ok(mesh)
}
