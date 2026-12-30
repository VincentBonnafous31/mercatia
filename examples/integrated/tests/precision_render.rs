use mercatia_core::{
    camera::{Camera, Projection, Viewport},
    draping::{DrapeOptions, TileSurface},
    geodesy::Geodetic,
    prepared::PreparedScene,
    scene::{Geometry, LayerId, ObjectId, Scene},
    terrain::TerrainMesh,
    tiles::{Coverage, Kind, Tile, TileData, TileKey},
};
use mercatia_wgpu::{
    readback,
    renderer::{OUTPUT_FORMAT, Renderer},
    wgpu,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
struct Fixture {
    viewport: [u32; 2],
    distance_m: f64,
    vertical_fov_deg: f64,
    markers: Vec<Marker>,
}

#[derive(Deserialize)]
struct Marker {
    id: u64,
    pixel: [f64; 2],
    geodetic_deg: [f64; 2],
}

#[test]
#[ignore = "requires a GPU for a pixel-centroid measurement at ten independent references"]
fn nadir_marker_centroids_match_independent_pixels() {
    let fixture: Fixture =
        serde_json::from_str(include_str!("../../../fixtures/s5/precision.json")).unwrap();
    assert!(fixture.markers.len() >= 10);
    let [width, height] = fixture.viewport;
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();
    println!("Adapter: {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = Renderer::new(
        &device,
        &queue,
        fixture.viewport,
        OUTPUT_FORMAT,
        32 * 1024 * 1024,
    )
    .unwrap();
    let mut keys = Vec::new();
    let mut tiles = Vec::new();
    for (x, y) in [
        (131_071, 65_535),
        (131_072, 65_535),
        (131_071, 65_536),
        (131_072, 65_536),
    ] {
        let key = TileKey::new("us2-precision", "v1", Kind::Height, 17, x, y).unwrap();
        let bounds = key.bounds().unwrap();
        let tile = Arc::new(Tile {
            key: key.clone(),
            bounds,
            width: 2,
            height: 2,
            data: TileData::Height(vec![0.0; 4]),
            coverage: Coverage::Exact,
            warnings: vec![],
        });
        let imagery = Tile {
            key: TileKey {
                kind: Kind::Imagery,
                ..key.clone()
            },
            bounds,
            width: 2,
            height: 2,
            data: TileData::Imagery([86, 93, 110, 255].repeat(4)),
            coverage: Coverage::Exact,
            warnings: vec![],
        };
        renderer
            .upload(
                key.clone(),
                &TerrainMesh::build(&tile, 0.0).unwrap(),
                &imagery,
            )
            .unwrap();
        keys.push(key);
        tiles.push(tile);
    }

    let mut scene = Scene::default();
    let layer = LayerId(0);
    scene.add_layer(layer).unwrap();
    let half_side_deg = 0.0000014;
    for marker in &fixture.markers {
        let [lon, lat] = marker.geodetic_deg;
        let outer = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(x, y)| {
                Geodetic::new(lon + x * half_side_deg, lat + y * half_side_deg, 0.0).unwrap()
            })
            .collect();
        scene
            .insert(
                ObjectId(marker.id),
                layer,
                Geometry::Polygon {
                    outer,
                    holes: vec![],
                },
            )
            .unwrap();
    }
    let viewport = Viewport::new(width, height).unwrap();
    let projection = Projection::new(fixture.vertical_fov_deg, 0.1, 1000.0).unwrap();
    let camera = Camera::new(
        Geodetic::new(0.0, 0.0, 0.0).unwrap(),
        fixture.distance_m,
        0.0,
        0.0,
        viewport,
        projection,
    )
    .unwrap();
    let surface = TileSurface::new(tiles);
    let mut prepared = PreparedScene::default();
    let changed = prepared
        .update(&scene, &surface, 0, DrapeOptions::default())
        .unwrap();
    renderer.sync_objects(&prepared, &changed).unwrap();
    renderer.render(&camera, &keys).unwrap();
    renderer.render_objects(&camera, &scene).unwrap();
    let rgba = readback::rgba(&renderer).unwrap();
    assert!(pollster::block_on(scope.pop()).is_none());
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/us2");
    std::fs::create_dir_all(&out).unwrap();
    image::save_buffer(
        out.join("precision-nadir.png"),
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .unwrap();
    let mut max_error = 0.0_f64;
    for marker in &fixture.markers {
        let [x, y] = marker.pixel;
        let (cx, cy) = (x as usize, y as usize);
        let (mut count, mut sx, mut sy) = (0, 0.0, 0.0);
        for row in cy - 10..=cy + 10 {
            for col in cx - 10..=cx + 10 {
                let i = (row * width as usize + col) * 4;
                let color = &rgba[i..i + 4];
                if color != [86, 93, 110, 255] && color != [3, 5, 10, 255] {
                    count += 1;
                    sx += col as f64 + 0.5;
                    sy += row as f64 + 0.5;
                }
            }
        }
        assert!(
            count >= 49,
            "marker {} is missing or incomplete ({count} pixels)",
            marker.id
        );
        let n = f64::from(count);
        let error = (sx / n - x).hypot(sy / n - y);
        assert!(error <= 1.0, "marker {}: {error:.3} pixels", marker.id);
        max_error = max_error.max(error);
    }
    println!(
        "{} raster centroids, maximum error: {max_error:.3} px",
        fixture.markers.len()
    );
}
