use mercatia_core::tiles::{Coverage, Kind, LocalSource, TileData, TileKey};
use serde_json::json;
use std::path::PathBuf;

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("mercatia-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        let data = [0.0_f32, 10.0, 20.0, 30.0];
        let mut bytes = Vec::new();
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend(2_u32.to_le_bytes());
        for v in data {
            bytes.extend(v.to_le_bytes());
        }
        std::fs::write(path.join("height.bin"), bytes).unwrap();
        let manifest = json!({"schema_version":1,"id":"test","version":"1",
            "tile_scheme":"geographic-2x1-north-origin","bounds":[-180.0,-90.0,180.0,90.0],
            "levels":[0,1],"tile_size":2,"layers":["height"],"license":"MIT","attribution":"test",
            "tiles":[{"level":0,"x":1,"y":0,"kind":"height","path":"height.bin",
                "width":2,"height":2,"bounds":[0.0,-90.0,180.0,90.0]}]});
        std::fs::write(
            path.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        Self(path)
    }
    fn key(&self, level: u8, x: u32, y: u32) -> TileKey {
        TileKey::new("test", "1", Kind::Height, level, x, y).unwrap()
    }
    fn edit(&self, change: impl FnOnce(&mut serde_json::Value)) {
        let path = self.0.join("manifest.json");
        let mut value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        change(&mut value);
        std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn exact_parent_and_missing_coverage_are_distinct() {
    let f = Fixture::new("fallback");
    let source = LocalSource::open(&f.0).unwrap();
    let exact = source.load(&f.key(0, 1, 0)).unwrap();
    assert_eq!(exact.coverage, Coverage::Exact);
    assert_eq!(exact.sample(90.0, 0.0).unwrap(), 15.0);
    let fallback = source.load(&f.key(1, 2, 0)).unwrap();
    assert_eq!(fallback.key.level, 0);
    assert!(matches!(fallback.coverage, Coverage::Fallback { .. }));
    assert!(source.load(&f.key(1, 0, 0)).is_err());
    assert!(exact.sample(-1.0, 0.0).is_err());
}
#[test]
fn malformed_keys_manifests_and_paths_are_rejected() {
    assert!(TileKey::new("x", "1", Kind::Height, 0, 2, 0).is_err());
    assert!(TileKey::new("x", "1", Kind::Height, 31, 0, 0).is_err());
    let f = Fixture::new("path");
    f.edit(|v| v["tiles"][0]["path"] = json!("../outside.bin"));
    assert!(LocalSource::open(&f.0).is_err());
    let f = Fixture::new("bounds");
    f.edit(|v| v["tiles"][0]["bounds"] = json!([1.0, -90.0, 180.0, 90.0]));
    assert!(LocalSource::open(&f.0).is_err());
}
#[test]
fn truncated_height_infinity_and_missing_samples() {
    let f = Fixture::new("truncated");
    std::fs::write(f.0.join("height.bin"), [0_u8; 9]).unwrap();
    let source = LocalSource::open(&f.0).unwrap();
    assert!(source.load(&f.key(0, 1, 0)).is_err());
    let f = Fixture::new("nan");
    let mut bytes = std::fs::read(f.0.join("height.bin")).unwrap();
    bytes[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
    std::fs::write(f.0.join("height.bin"), &bytes).unwrap();
    let tile = LocalSource::open(&f.0)
        .unwrap()
        .load(&f.key(0, 1, 0))
        .unwrap();
    assert!(matches!(tile.data, TileData::Height(_)));
    assert!(tile.sample(90.0, 0.0).is_err());
    assert_eq!(tile.sample(180.0, -90.0).unwrap(), 30.0);
    bytes[8..12].copy_from_slice(&f32::INFINITY.to_le_bytes());
    std::fs::write(f.0.join("height.bin"), &bytes).unwrap();
    assert!(
        LocalSource::open(&f.0)
            .unwrap()
            .load(&f.key(0, 1, 0))
            .is_err()
    );
}
#[test]
fn png_dimensions_and_source_versions_are_checked() {
    let f = Fixture::new("png");
    f.edit(|v| {
        v["layers"] = json!(["imagery"]);
        v["tiles"][0]["kind"] = json!("imagery");
        v["tiles"][0]["path"] = json!("color.png");
    });
    image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]))
        .save(f.0.join("color.png"))
        .unwrap();
    let source = LocalSource::open(&f.0).unwrap();
    let key = TileKey::new("test", "1", Kind::Imagery, 0, 1, 0).unwrap();
    assert!(source.load(&key).is_err());
    assert!(
        source
            .load(&TileKey::new("test", "2", Kind::Imagery, 0, 1, 0).unwrap())
            .is_err()
    );
}
