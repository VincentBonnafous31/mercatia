//! CPU terrain preparation. Missing grid cells are omitted, never flattened.
use crate::{
    error::{Error, Result},
    geodesy::{Geodetic, local_f32},
    tiles::{Tile, TileData},
};
use glam::DVec3;
#[derive(Debug, Clone)]
pub struct TerrainMesh {
    pub origin: DVec3,
    pub positions: Vec<DVec3>,
    pub vertices: Vec<[f32; 5]>,
    pub indices: Vec<u32>,
    pub surface_indices: usize,
    pub missing_cells: usize,
}
impl TerrainMesh {
    /// Conservative edge sag and height-range skirt, in metres, capped at 100 km.
    pub fn recommended_skirt(tile: &Tile) -> Result<f64> {
        let TileData::Height(values) = &tile.data else {
            return Err(Error::InvalidData("terrain needs heights".into()));
        };
        if tile.width < 2 || tile.height < 2 {
            return Err(Error::InvalidData("invalid grid dimensions".into()));
        }
        let [w, s, e, n] = tile.key.bounds()?;
        let angle = ((e - w) / f64::from(tile.width - 1))
            .max((n - s) / f64::from(tile.height - 1))
            .to_radians();
        let (min, max) = values
            .iter()
            .filter(|v| v.is_finite())
            .fold((0.0_f64, 0.0_f64), |(min, max), &v| {
                (min.min(f64::from(v)), max.max(f64::from(v)))
            });
        Ok(
            (crate::geodesy::SEMI_MAJOR * (1.0 - angle.cos()) + max - min + 10.0)
                .clamp(10.0, 100_000.0),
        )
    }
    /// Builds shared-node terrain and optional downward skirts in metres.
    pub fn build(tile: &Tile, skirt_depth: f64) -> Result<Self> {
        let TileData::Height(samples) = &tile.data else {
            return Err(Error::InvalidData("terrain needs heights".into()));
        };
        if tile.width < 2
            || tile.height < 2
            || tile.width > 4097
            || tile.height > 4097
            || samples.len() != tile.width as usize * tile.height as usize
            || !skirt_depth.is_finite()
            || !(0.0..=100_000.0).contains(&skirt_depth)
        {
            return Err(Error::InvalidData("invalid terrain grid or skirt".into()));
        }
        let [w, s, e, n] = tile.key.bounds()?;
        if tile.bounds != [w, s, e, n] {
            return Err(Error::InvalidData("terrain bounds mismatch".into()));
        }
        let origin = Geodetic::new((w + e) / 2.0, (s + n) / 2.0, 0.0)?.to_ecef();
        let mut mesh = Self {
            origin,
            positions: Vec::new(),
            vertices: Vec::new(),
            indices: Vec::new(),
            surface_indices: 0,
            missing_cells: 0,
        };
        for row in 0..tile.height {
            for col in 0..tile.width {
                let u = f64::from(col) / f64::from(tile.width - 1);
                let v = f64::from(row) / f64::from(tile.height - 1);
                let height = f64::from(samples[(row * tile.width + col) as usize]);
                if height.is_infinite() {
                    return Err(Error::InvalidData("infinite terrain height".into()));
                }
                // Missing nodes are never referenced by surface or skirt triangles.
                let position = if height.is_nan() {
                    origin
                } else {
                    Geodetic::new(w + (e - w) * u, n - (n - s) * v, height)?.to_ecef()
                };
                let local = local_f32(position, origin)?;
                mesh.positions.push(position);
                mesh.vertices
                    .push([local[0], local[1], local[2], u as f32, v as f32]);
            }
        }
        let mut valid = vec![false; ((tile.width - 1) * (tile.height - 1)) as usize];
        for row in 0..tile.height - 1 {
            for col in 0..tile.width - 1 {
                let a = row * tile.width + col;
                let b = a + 1;
                let c = a + tile.width;
                let d = c + 1;
                if [a, b, c, d]
                    .iter()
                    .any(|&i| !samples[i as usize].is_finite())
                {
                    mesh.missing_cells += 1;
                    continue;
                }
                valid[(row * (tile.width - 1) + col) as usize] = true;
                mesh.indices.extend([a, c, b, b, c, d]);
            }
        }
        mesh.surface_indices = mesh.indices.len();
        if skirt_depth > 0.0 {
            let mut edges = Vec::new();
            for col in 0..tile.width - 1 {
                if valid[col as usize] {
                    edges.push((col, col + 1));
                }
                if valid[((tile.height - 2) * (tile.width - 1) + col) as usize] {
                    let a = (tile.height - 1) * tile.width + col;
                    edges.push((a + 1, a));
                }
            }
            for row in 0..tile.height - 1 {
                if valid[(row * (tile.width - 1)) as usize] {
                    edges.push(((row + 1) * tile.width, row * tile.width));
                }
                if valid[(row * (tile.width - 1) + tile.width - 2) as usize] {
                    let a = row * tile.width + tile.width - 1;
                    edges.push((a, a + tile.width));
                }
            }
            for (a, b) in edges {
                let base = mesh.vertices.len() as u32;
                for index in [a, b] {
                    let p = Geodetic::from_ecef(mesh.positions[index as usize])?;
                    let p = p.with_height(p.height() - skirt_depth)?.to_ecef();
                    let local = local_f32(p, origin)?;
                    let uv = mesh.vertices[index as usize];
                    mesh.positions.push(p);
                    mesh.vertices
                        .push([local[0], local[1], local[2], uv[3], uv[4]]);
                }
                mesh.indices.extend([a, b, base, b, base + 1, base]);
            }
        }
        Ok(mesh)
    }
}
