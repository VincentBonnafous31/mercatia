use mercatia_core::{
    cache::{Budgets, TileCache},
    loader::Loader,
    tiles::{Coverage, Kind, Tile, TileData, TileKey},
};
use std::{path::PathBuf, sync::Arc};
fn dirs(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("mercatia-cache-{name}-{}", std::process::id()));
    let source = root.join("prepared");
    let cache = root.join("derived");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("keep.txt"), "immutable").unwrap();
    (source, cache)
}
fn tile(x: u32) -> Tile {
    let key = TileKey::new("source", "v1", Kind::Height, 0, x, 0).unwrap();
    Tile {
        bounds: key.bounds().unwrap(),
        key,
        width: 2,
        height: 2,
        data: TileData::Height(vec![1.0, 2.0, 3.0, f32::NAN]),
        coverage: Coverage::Exact,
        warnings: vec![],
    }
}
#[test]
fn persistent_cache_survives_restart_and_purge_preserves_prepared_data() {
    let (source, path) = dirs("restart");
    let budgets = Budgets {
        cpu_bytes: 1024,
        disk_bytes: 4096,
    };
    let mut cache = TileCache::open(&path, std::slice::from_ref(&source), budgets).unwrap();
    assert!(cache.get(&tile(0).key).unwrap().is_none());
    cache.put(Arc::new(tile(0))).unwrap();
    drop(cache);
    let mut cache = TileCache::open(&path, std::slice::from_ref(&source), budgets).unwrap();
    let restored = cache.get(&tile(0).key).unwrap().unwrap();
    assert!(restored.sample(-90.0, 0.0).is_err());
    cache.purge().unwrap();
    assert!(cache.get(&tile(0).key).unwrap().is_none());
    assert_eq!(
        std::fs::read_to_string(source.join("keep.txt")).unwrap(),
        "immutable"
    );
    assert!(TileCache::open(&source, std::slice::from_ref(&source), budgets).is_err());
    assert!(
        TileCache::open(
            source.join("nested"),
            std::slice::from_ref(&source),
            budgets
        )
        .is_err()
    );
    std::fs::remove_dir_all(source.parent().unwrap()).unwrap();
}
#[test]
fn budgets_evict_lru_and_refuse_unowned_directories() {
    let (source, path) = dirs("budgets");
    let mut cache = TileCache::open(
        &path,
        std::slice::from_ref(&source),
        Budgets {
            cpu_bytes: 16,
            disk_bytes: 4096,
        },
    )
    .unwrap();
    cache.put(Arc::new(tile(0))).unwrap();
    cache.put(Arc::new(tile(1))).unwrap();
    assert!(cache.cpu_bytes() <= 16);
    assert!(cache.disk_bytes().unwrap() <= 4096);
    let root = source.parent().unwrap();
    let foreign = root.join("foreign");
    std::fs::create_dir_all(&foreign).unwrap();
    std::fs::write(foreign.join("data"), "keep").unwrap();
    assert!(
        TileCache::open(
            &foreign,
            std::slice::from_ref(&source),
            Budgets {
                cpu_bytes: 16,
                disk_bytes: 4096
            }
        )
        .is_err()
    );
    let mut tiny = TileCache::open(
        root.join("tiny"),
        std::slice::from_ref(&source),
        Budgets {
            cpu_bytes: 1,
            disk_bytes: 1,
        },
    )
    .unwrap();
    assert!(tiny.put(Arc::new(tile(0))).is_err());
    assert_eq!(tiny.disk_bytes().unwrap(), 0);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn loader_rejects_stale_requests_and_zero_capacity() {
    assert!(Loader::new(vec![], None, 0).is_err());
    let mut loader = Loader::new(vec![], None, 2).unwrap();
    loader.set_generation(5);
    assert!(loader.request(tile(0).key, 4).is_err());
    loader.request(tile(0).key, 5).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if let Some(result) = loader.poll() {
            assert!(result.result.is_err());
            assert_eq!(result.generation, 5);
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[test]
fn exact_prepared_tile_takes_priority_over_cached_ancestor() {
    use mercatia_core::tiles::LocalSource;
    let (source, path) = dirs("priority");
    let mut bytes = Vec::new();
    bytes.extend(2_u32.to_le_bytes());
    bytes.extend(2_u32.to_le_bytes());
    for _ in 0..4 {
        bytes.extend(42_f32.to_le_bytes());
    }
    std::fs::write(source.join("child.bin"), bytes).unwrap();
    let manifest = serde_json::json!({"schema_version":1,"id":"source","version":"v1",
        "tile_scheme":"geographic-2x1-north-origin","bounds":[-180.0,-90.0,180.0,90.0],
        "levels":[0,1],"tile_size":2,"layers":["height"],"license":"MIT","attribution":"test",
        "tiles":[{"level":1,"x":0,"y":0,"kind":"height","path":"child.bin",
            "width":2,"height":2,"bounds":[-180.0,0.0,-90.0,90.0]}]});
    std::fs::write(
        source.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let mut cache = TileCache::open(
        &path,
        std::slice::from_ref(&source),
        Budgets {
            cpu_bytes: 1024,
            disk_bytes: 4096,
        },
    )
    .unwrap();
    cache.put(Arc::new(tile(0))).unwrap();
    let mut loader =
        Loader::new(vec![LocalSource::open(&source).unwrap()], Some(cache), 2).unwrap();
    let key = TileKey::new("source", "v1", Kind::Height, 1, 0, 0).unwrap();
    loader.request(key.clone(), 0).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if let Some(result) = loader.poll() {
            assert_eq!(result.result.unwrap().key, key);
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    drop(loader);
    std::fs::remove_dir_all(source.parent().unwrap()).unwrap();
}
