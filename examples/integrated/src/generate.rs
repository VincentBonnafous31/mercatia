//! Reproducible, entirely synthetic local S5 tiles.
use mercatia_core::{
    error::{Error, Result},
    tiles::{Kind, Manifest, SCHEME, TileEntry, TileKey},
};
use std::{collections::BTreeSet, path::Path};
fn io(path: &Path, e: std::io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source: e,
    }
}
/// Analytic ellipsoidal metres. This is a test surface, not Earth elevation.
pub fn elevation(lon: f64, lat: f64) -> f64 {
    let mountain = 4200.0 * (-((lon - 6.0) / 2.0).powi(2) - ((lat - 45.0) / 1.5).powi(2)).exp();
    500.0 * (lon.to_radians() * 3.0).sin() * lat.to_radians().cos().powi(2) + mountain
}
/// Refuses nonempty output directories. Seed controls synthetic colour only.
pub fn generate(root: &Path, seed: u64) -> Result<()> {
    if root.exists()
        && std::fs::read_dir(root)
            .map_err(|e| io(root, e))?
            .next()
            .is_some()
    {
        return Err(Error::InvalidData("output directory must be empty".into()));
    }
    std::fs::create_dir_all(root).map_err(|e| io(root, e))?;
    let mut keys = BTreeSet::new();
    for level in 0..=3_u8 {
        for y in 0..1_u32 << level {
            for x in 0..2_u32 << level {
                keys.insert((level, x, y));
            }
        }
    }
    for level in 4..=16_u8 {
        for (lon, lat) in [
            (6.0_f64, 45.0_f64),
            (179.9, 10.0),
            (-179.9, 10.0),
            (0.0, 85.0),
        ] {
            let step = 180.0 / f64::from(1_u32 << level);
            let x = ((lon + 180.0) / step).floor() as i64;
            let y = ((90.0 - lat) / step).floor() as i64;
            for dy in -2..=3 {
                for dx in -2..=3 {
                    let xx = (x.div_euclid(2) * 2 + dx).rem_euclid(2_i64 << level);
                    let yy = y.div_euclid(2) * 2 + dy;
                    if (0..1_i64 << level).contains(&yy) {
                        keys.insert((level, xx as u32, yy as u32));
                    }
                }
            }
        }
    }
    let size = 33_u32;
    let mut manifest = Manifest {
        schema_version: 1,
        id: "s5-synthetic".into(),
        version: format!("3-seed-{seed}"),
        tile_scheme: SCHEME.into(),
        bounds: [-180.0, -90.0, 180.0, 90.0],
        levels: (0..=16).collect(),
        tile_size: size,
        layers: vec![Kind::Height, Kind::Imagery],
        license: "MIT OR Apache-2.0".into(),
        attribution:
            "Mercatia contributors; synthetic terrain and imagery, not geographic observations"
                .into(),
        tiles: vec![],
    };
    for (level, x, y) in keys {
        let key = TileKey::new(&manifest.id, &manifest.version, Kind::Height, level, x, y)?;
        let bounds = key.bounds()?;
        let [w, s, e, n] = bounds;
        let mut heights = Vec::with_capacity((8 + size * size * 4) as usize);
        heights.extend(size.to_le_bytes());
        heights.extend(size.to_le_bytes());
        let mut image = image::RgbaImage::new(size, size);
        for row in 0..size {
            for col in 0..size {
                let lon = w + (e - w) * f64::from(col) / f64::from(size - 1);
                let lat = n - (n - s) * f64::from(row) / f64::from(size - 1);
                let h = elevation(lon, lat);
                // Deliberate gap in one remote tile, represented as NaN.
                let missing = level == 3
                    && x == 1
                    && y == 3
                    && (12..=16).contains(&row)
                    && (12..=16).contains(&col);
                heights.extend((if missing { f32::NAN } else { h as f32 }).to_le_bytes());
                let land = (lon.to_radians() * 2.0 + seed as f64 * 0.001).sin()
                    + (lat.to_radians() * 3.0).cos() * 0.7;
                let grid = lon.rem_euclid(10.0) < 0.15 || lat.rem_euclid(10.0) < 0.15;
                let color = if grid {
                    [150, 170, 180, 255]
                } else if h > 1500.0 {
                    [205, 190, 155, 255]
                } else if land > 0.1 {
                    [55, 125 + (h.max(0.0) / 40.0) as u8, 70, 255]
                } else {
                    [22, 65, 112, 255]
                };
                image.put_pixel(col, row, image::Rgba(color));
            }
        }
        for kind in [Kind::Height, Kind::Imagery] {
            let relative = match kind {
                Kind::Height => format!("height/{level}/{x}/{y}.bin"),
                Kind::Imagery => format!("imagery/{level}/{x}/{y}.png"),
            };
            let path = root.join(&relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
            }
            match kind {
                Kind::Height => std::fs::write(&path, &heights).map_err(|e| io(&path, e))?,
                Kind::Imagery => image
                    .save(&path)
                    .map_err(|e| Error::InvalidData(e.to_string()))?,
            }
            manifest.tiles.push(TileEntry {
                level,
                x,
                y,
                kind,
                path: relative.into(),
                width: size,
                height: size,
                bounds,
            });
        }
    }
    let path = root.join("manifest.json");
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&manifest).map_err(|e| Error::InvalidData(e.to_string()))?,
    )
    .map_err(|e| io(&path, e))?;
    let path = root.join("generator.json");
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&serde_json::json!({
        "generator_version":1,"seed":seed,"tile_entries":manifest.tiles.len(),
        "surface":"500 sin(3 longitude) cos(latitude)^2 + Gaussian mountain at 6E 45N",
        "gap":"level 3, x 1, y 3, nodes rows/columns 12..16",
        "profiles":"A/B/C object generation not yet implemented",
        "license":"MIT OR Apache-2.0"}))
        .map_err(|e| Error::InvalidData(e.to_string()))?,
    )
    .map_err(|e| io(&path, e))?;
    crate::control_scene::write(root)?;
    Ok(())
}
