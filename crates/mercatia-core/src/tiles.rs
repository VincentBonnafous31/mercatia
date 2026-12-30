//! Read-only S5 geographic quadtree sources. No network provider is used.
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::Read,
    path::{Component, Path, PathBuf},
};

pub const SCHEME: &str = "geographic-2x1-north-origin";
const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Imagery,
    Height,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileKey {
    pub source: String,
    pub version: String,
    pub kind: Kind,
    pub level: u8,
    pub x: u32,
    pub y: u32,
}
impl TileKey {
    pub fn new(source: &str, version: &str, kind: Kind, level: u8, x: u32, y: u32) -> Result<Self> {
        let key = Self {
            source: source.into(),
            version: version.into(),
            kind,
            level,
            x,
            y,
        };
        key.validate()?;
        Ok(key)
    }
    pub fn validate(&self) -> Result<()> {
        if self.source.is_empty()
            || self.version.is_empty()
            || self.source.len() > 128
            || self.version.len() > 128
            || self.level > 24
            || self.x >= (2_u32 << self.level)
            || self.y >= (1_u32 << self.level)
        {
            return Err(Error::InvalidData("invalid geographic tile key".into()));
        }
        Ok(())
    }
    pub fn parent(&self) -> Option<Self> {
        if self.level == 0 {
            None
        } else {
            Some(Self {
                level: self.level - 1,
                x: self.x / 2,
                y: self.y / 2,
                ..self.clone()
            })
        }
    }
    /// West, south, east, north in degrees; eastern boundary may be +180.
    pub fn bounds(&self) -> Result<[f64; 4]> {
        self.validate()?;
        let step = 180.0 / f64::from(1_u32 << self.level);
        let west = -180.0 + f64::from(self.x) * step;
        let north = 90.0 - f64::from(self.y) * step;
        Ok([west, north - step, west + step, north])
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileEntry {
    pub level: u8,
    pub x: u32,
    pub y: u32,
    pub kind: Kind,
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub bounds: [f64; 4],
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub id: String,
    pub version: String,
    pub tile_scheme: String,
    pub bounds: [f64; 4],
    pub levels: Vec<u8>,
    pub tile_size: u32,
    pub layers: Vec<Kind>,
    pub license: String,
    pub attribution: String,
    pub tiles: Vec<TileEntry>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Coverage {
    Exact,
    Fallback { requested: TileKey },
}
#[derive(Debug, Clone)]
pub enum TileData {
    Imagery(Vec<u8>),
    Height(Vec<f32>),
}
#[derive(Debug, Clone)]
pub struct Tile {
    pub key: TileKey,
    pub bounds: [f64; 4],
    pub width: u32,
    pub height: u32,
    pub data: TileData,
    pub coverage: Coverage,
    pub warnings: Vec<String>,
}
impl Tile {
    pub fn bytes(&self) -> usize {
        match &self.data {
            TileData::Imagery(v) => v.len(),
            TileData::Height(v) => v.len() * 4,
        }
    }
    /// Bilinear height in ellipsoidal metres. Missing contributing nodes are errors.
    pub fn sample(&self, longitude: f64, latitude: f64) -> Result<f64> {
        let TileData::Height(values) = &self.data else {
            return Err(Error::InvalidData("imagery has no height".into()));
        };
        let [w, s, e, n] = self.bounds;
        if !longitude.is_finite()
            || !latitude.is_finite()
            || longitude < w
            || longitude > e
            || latitude < s
            || latitude > n
        {
            return Err(Error::MissingCoverage);
        }
        if self.width < 2
            || self.height < 2
            || values.len() != self.width as usize * self.height as usize
        {
            return Err(Error::InvalidData("invalid height dimensions".into()));
        }
        let x = (longitude - w) / (e - w) * f64::from(self.width - 1);
        let y = (n - latitude) / (n - s) * f64::from(self.height - 1);
        let col = (x.floor() as u32).min(self.width - 2);
        let row = (y.floor() as u32).min(self.height - 2);
        let tx = x - f64::from(col);
        let ty = y - f64::from(row);
        let mut height = 0.0;
        for (dx, dy, weight) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            if weight <= 0.0 {
                continue;
            }
            let value = f64::from(values[((row + dy) * self.width + col + dx) as usize]);
            if !value.is_finite() {
                return Err(Error::MissingCoverage);
            }
            height += weight * value;
        }
        Ok(height)
    }
}
#[derive(Debug, Clone)]
pub struct LocalSource {
    root: PathBuf,
    manifest: Manifest,
}
pub(crate) fn io_error(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source,
    }
}
pub(crate) fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path).map_err(|e| io_error(path, e))?;
    if file.metadata().map_err(|e| io_error(path, e))?.len() > limit {
        return Err(Error::InvalidData(format!(
            "{} exceeds byte limit",
            path.display()
        )));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| io_error(path, e))?;
    if bytes.len() as u64 > limit {
        return Err(Error::BudgetExceeded);
    }
    Ok(bytes)
}
fn dimensions(width: u32, height: u32) -> Result<usize> {
    if !(2..=4097).contains(&width) || !(2..=4097).contains(&height) {
        return Err(Error::InvalidData(
            "tile dimensions outside 2..=4097".into(),
        ));
    }
    Ok(width as usize * height as usize)
}
impl LocalSource {
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|e| io_error(root.as_ref(), e))?;
        let path = root.join("manifest.json");
        let manifest: Manifest = serde_json::from_slice(&read_limited(&path, 16 * 1024 * 1024)?)
            .map_err(|e| Error::InvalidData(format!("{}: {e}", path.display())))?;
        if manifest.schema_version != 1
            || manifest.tile_scheme != SCHEME
            || manifest.license.is_empty()
            || manifest.attribution.is_empty()
            || manifest.levels.is_empty()
            || manifest.layers.is_empty()
            || manifest.levels.iter().any(|&v| v > 24)
            || !(2..=4097).contains(&manifest.tile_size)
        {
            return Err(Error::InvalidData(
                "unsupported or incomplete manifest".into(),
            ));
        }
        let [w, s, e, n] = manifest.bounds;
        if !manifest.bounds.into_iter().all(f64::is_finite)
            || w < -180.0
            || e > 180.0
            || s < -90.0
            || n > 90.0
            || w >= e
            || s >= n
        {
            return Err(Error::InvalidData("invalid source bounds".into()));
        }
        TileKey::new(&manifest.id, &manifest.version, Kind::Height, 0, 0, 0)?;
        let mut seen = HashSet::new();
        for entry in &manifest.tiles {
            let key = TileKey::new(
                &manifest.id,
                &manifest.version,
                entry.kind,
                entry.level,
                entry.x,
                entry.y,
            )?;
            if !seen.insert(key.clone())
                || !manifest.levels.contains(&entry.level)
                || !manifest.layers.contains(&entry.kind)
            {
                return Err(Error::InvalidData("duplicate or undeclared tile".into()));
            }
            dimensions(entry.width, entry.height)?;
            if entry.path.as_os_str().is_empty()
                || entry
                    .path
                    .components()
                    .any(|p| !matches!(p, Component::Normal(_)))
            {
                return Err(Error::InvalidData(
                    "tile path must remain inside source".into(),
                ));
            }
            let expected = key.bounds()?;
            if !entry
                .bounds
                .into_iter()
                .zip(expected)
                .all(|(a, b)| a.is_finite() && (a - b).abs() < 1e-10)
                || expected[0] < w
                || expected[1] < s
                || expected[2] > e
                || expected[3] > n
            {
                return Err(Error::InvalidData(
                    "tile bounds disagree with key/source".into(),
                ));
            }
        }
        Ok(Self { root, manifest })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn load_exact(&self, key: &TileKey) -> Result<Tile> {
        key.validate()?;
        if key.source != self.manifest.id || key.version != self.manifest.version {
            return Err(Error::InvalidData("source/version mismatch".into()));
        }
        let entry = self
            .manifest
            .tiles
            .iter()
            .find(|t| t.kind == key.kind && t.level == key.level && t.x == key.x && t.y == key.y)
            .ok_or(Error::MissingCoverage)?;
        let path = self.root.join(&entry.path);
        let canonical = path.canonicalize().map_err(|e| io_error(&path, e))?;
        if !canonical.starts_with(&self.root) {
            return Err(Error::InvalidData("tile link leaves source".into()));
        }
        let bytes = read_limited(&canonical, MAX_FILE_BYTES)?;
        let count = dimensions(entry.width, entry.height)?;
        let data = match key.kind {
            Kind::Height => {
                if bytes.len() != 8 + count * 4 {
                    return Err(Error::InvalidData(
                        "truncated or oversized height grid".into(),
                    ));
                }
                let width = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                let height = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
                if width != entry.width || height != entry.height {
                    return Err(Error::InvalidData("height header mismatch".into()));
                }
                let samples: Vec<_> = bytes[8..]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
                    .collect();
                if samples.iter().any(|v| {
                    v.is_infinite() || (v.is_finite() && !(-100_000.0..=100_000.0).contains(v))
                }) {
                    return Err(Error::InvalidData("height outside supported range".into()));
                }
                TileData::Height(samples)
            }
            Kind::Imagery => {
                let mut reader = image::ImageReader::with_format(
                    std::io::Cursor::new(bytes),
                    image::ImageFormat::Png,
                );
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(entry.width);
                limits.max_image_height = Some(entry.height);
                limits.max_alloc = Some(MAX_FILE_BYTES);
                reader.limits(limits);
                let image = reader
                    .decode()
                    .map_err(|e| Error::InvalidData(format!("invalid PNG: {e}")))?;
                if image.width() != entry.width
                    || image.height() != entry.height
                    || image.color() != image::ColorType::Rgba8
                {
                    return Err(Error::InvalidData(
                        "PNG must match declared RGBA8 dimensions".into(),
                    ));
                }
                TileData::Imagery(image.into_rgba8().into_raw())
            }
        };
        Ok(Tile {
            key: key.clone(),
            bounds: entry.bounds,
            width: entry.width,
            height: entry.height,
            data,
            coverage: Coverage::Exact,
            warnings: vec![],
        })
    }
    /// Chooses the nearest readable ancestor and retains failure diagnostics.
    pub fn load(&self, requested: &TileKey) -> Result<Tile> {
        requested.validate()?;
        if requested.source != self.manifest.id || requested.version != self.manifest.version {
            return Err(Error::InvalidData("source/version mismatch".into()));
        }
        let mut key = Some(requested.clone());
        let mut warnings = Vec::new();
        while let Some(current) = key {
            match self.load_exact(&current) {
                Ok(mut tile) => {
                    if current != *requested {
                        tile.coverage = Coverage::Fallback {
                            requested: requested.clone(),
                        };
                    }
                    tile.warnings = warnings;
                    return Ok(tile);
                }
                Err(error) => warnings.push(error.to_string()),
            }
            key = current.parent();
        }
        Err(Error::InvalidData(format!(
            "no local coverage: {}",
            warnings.join("; ")
        )))
    }
}
