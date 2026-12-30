use mercatia_core::{
    camera::{Camera, Projection, Viewport},
    draping::{DrapeOptions, TileSurface},
    geodesy::Geodetic,
    picking::PickIndex,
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
use std::{path::Path, sync::Arc};

const SIZE: [u32; 2] = [1280, 720];
const GRID: u32 = 65;
const STEP: f64 = 180.0 / 4096.0;
const MID: f64 = STEP / 2.0;
const DISTANCE: f64 = 2200.0;
const RIDGE_HALF_WIDTH: f64 = 5.0 * STEP / 64.0;
const RIDGE_HEIGHT: f64 = 700.0;
const POLYGON_HALF_WIDTH: f64 = 0.003;
const LINE_NORTH: f64 = 0.005;

fn elevation(east: f64) -> f64 {
    RIDGE_HEIGHT * (1.0 - east.abs() / RIDGE_HALF_WIDTH).max(0.0)
}

fn source_point(east: f64, north: f64) -> Geodetic {
    Geodetic::new(MID + east, MID + north, 0.0).unwrap()
}

// Independent pinhole construction, without the Mercatia camera or geodesy API.
fn reference_pixel(east: f64, north: f64) -> [f64; 2] {
    fn ecef(lon: f64, lat: f64, h: f64) -> [f64; 3] {
        let a = 6_378_137.0;
        let f = 1.0 / 298.257_223_563;
        let e2 = f * (2.0 - f);
        let (s, c) = lat.to_radians().sin_cos();
        let n = a / (1.0 - e2 * s * s).sqrt();
        let (sl, cl) = lon.to_radians().sin_cos();
        [(n + h) * c * cl, (n + h) * c * sl, (n * (1.0 - e2) + h) * s]
    }
    let target = ecef(MID, MID, 0.0);
    let xyz = ecef(MID + east, MID + north, elevation(east));
    let [x, y, z] = std::array::from_fn(|i| xyz[i] - target[i]);
    let (s, c) = MID.to_radians().sin_cos();
    let local_east = -x * s + y * c;
    let local_north = -x * s * c - y * s * s + z * c;
    let local_up = x * c * c + y * c * s + z * s;
    let (sin_tilt, cos_tilt) = 60_f64.to_radians().sin_cos();
    let depth = DISTANCE + sin_tilt * local_east - cos_tilt * local_up;
    let f = 360.0 / 22.5_f64.to_radians().tan();
    [
        640.0 - f * local_north / depth,
        360.0 - f * (cos_tilt * local_east + sin_tilt * local_up) / depth,
    ]
}

fn rgba_at(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * SIZE[0] as usize + x) * 4;
    pixels[i..i + 4].try_into().unwrap()
}

fn polygon_color(c: [u8; 4]) -> bool {
    c[0] > 250 && (200..=210).contains(&c[1]) && c[2] < 60
}
fn line_color(c: [u8; 4]) -> bool {
    c[0] < 60 && c[1] > 220 && (120..=135).contains(&c[2])
}

#[test]
#[ignore = "requires a GPU for the oblique drape and occlusion control"]
fn oblique_ridge_matches_reference_and_hides_the_far_slope() {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();
    println!("Adapter: {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer =
        Renderer::new(&device, &queue, SIZE, OUTPUT_FORMAT, 32 * 1024 * 1024).unwrap();
    let key = TileKey::new("us2-oblique", "v1", Kind::Height, 12, 4096, 2047).unwrap();
    let bounds = key.bounds().unwrap();
    assert_eq!(bounds, [0.0, 0.0, STEP, STEP]);
    let row: Vec<_> = (0..GRID)
        .map(|x| elevation(STEP * f64::from(x) / 64.0 - MID) as f32)
        .collect();
    let terrain = Arc::new(Tile {
        key: key.clone(),
        bounds,
        width: GRID,
        height: GRID,
        data: TileData::Height(row.repeat(GRID as usize)),
        coverage: Coverage::Exact,
        warnings: vec![],
    });
    let image = Tile {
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
            &TerrainMesh::build(&terrain, 0.0).unwrap(),
            &image,
        )
        .unwrap();

    let mut scene = Scene::default();
    let layer = LayerId(0);
    scene.add_layer(layer).unwrap();
    let w = POLYGON_HALF_WIDTH;
    let polygon = |west, east| Geometry::Polygon {
        outer: vec![
            source_point(west, -w),
            source_point(east, -w),
            source_point(east, w),
            source_point(west, w),
        ],
        holes: vec![],
    };
    let line = |west, east| {
        Geometry::Line(vec![
            source_point(west, LINE_NORTH),
            source_point(east, LINE_NORTH),
        ])
    };
    scene
        .insert(ObjectId(1), layer, polygon(-0.014, 0.014))
        .unwrap();
    scene
        .insert(ObjectId(2), layer, line(-0.014, 0.014))
        .unwrap();
    let camera = Camera::new(
        source_point(0.0, 0.0),
        DISTANCE,
        90.0,
        60.0,
        Viewport::new(SIZE[0], SIZE[1]).unwrap(),
        Projection::new(45.0, 0.1, 10_000.0).unwrap(),
    )
    .unwrap();
    let surface = TileSurface::new(vec![terrain]);
    let mut prepared = PreparedScene::default();
    let options = DrapeOptions {
        max_edge_m: 35.0,
        max_error_m: 0.25,
        max_depth: 16,
        ..Default::default()
    };
    let changed = prepared.update(&scene, &surface, 0, options).unwrap();
    renderer.sync_objects(&prepared, &changed).unwrap();
    renderer
        .render(&camera, std::slice::from_ref(&key))
        .unwrap();
    renderer.render_objects(&camera, &scene).unwrap();
    let visible = readback::rgba(&renderer).unwrap();
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/us2");
    std::fs::create_dir_all(&output).unwrap();
    image::save_buffer(
        output.join("oblique-ridge.png"),
        &visible,
        SIZE[0],
        SIZE[1],
        image::ColorType::Rgba8,
    )
    .unwrap();

    // Strictly interior on both the approach and the near slope.
    for y in 100..710 {
        for x in 520..760 {
            assert!(
                polygon_color(rgba_at(&visible, x, y)),
                "terrain showing through the near polygon at {x},{y}"
            );
        }
    }

    let mut index = PickIndex::default();
    index.synchronize(&scene).unwrap();
    for (north, color, id) in [
        (0.0, polygon_color as fn([u8; 4]) -> bool, ObjectId(1)),
        (LINE_NORTH, line_color as fn([u8; 4]) -> bool, ObjectId(2)),
    ] {
        let pixel = reference_pixel(-0.006, north);
        assert!(
            color(rgba_at(&visible, pixel[0] as usize, pixel[1] as usize)),
            "visible control {id:?} at {pixel:?}"
        );
        let point = index
            .pick(&scene, 0, camera.ray(pixel).unwrap(), &surface, 25.0)
            .unwrap();
        assert_eq!(point.object, Some(id));
    }

    // Measure both polygon edges and the line axis on independent rows, on
    // the flat approach, the ramp and near the crest. Exclude the kink itself.
    let mut max_error = 0.0_f64;
    for east in [-0.008, -0.006, -0.0045, -0.0025, -0.0015, -0.0007] {
        for north in [-w, w, LINE_NORTH] {
            let [x, y] = reference_pixel(east, north);
            let row = y as usize;
            let measured = if north == LINE_NORTH {
                let columns: Vec<_> = (x as usize - 12..=x as usize + 12)
                    .filter(|&column| line_color(rgba_at(&visible, column, row)))
                    .collect();
                (*columns.first().expect("line missing on reference row") + columns.last().unwrap())
                    as f64
                    / 2.0
                    + 0.5
            } else {
                (x as usize - 3..=x as usize + 3)
                    .filter(|&b| {
                        let left = polygon_color(rgba_at(&visible, b - 1, row));
                        let right = polygon_color(rgba_at(&visible, b, row));
                        if north > 0.0 {
                            !left && right
                        } else {
                            left && !right
                        }
                    })
                    .min_by(|a, b| (*a as f64 - x).abs().total_cmp(&(*b as f64 - x).abs()))
                    .expect("polygon edge missing on reference row") as f64
            };
            let error = (measured - x).abs();
            max_error = max_error.max(error);
            assert!(
                error <= 1.0,
                "east {east}, north {north}: expected {x:.3} at row {row}, observed {measured:.3}"
            );
        }
    }
    println!("18 screen controls, maximum horizontal difference: {max_error:.3} px");

    // Isolate both far-side fragments so the visible near slope cannot
    // paint the same object colour over the occlusion probes.
    scene.replace(ObjectId(1), polygon(0.006, 0.010)).unwrap();
    scene.replace(ObjectId(2), line(0.006, 0.010)).unwrap();
    let changed = prepared.update(&scene, &surface, 0, options).unwrap();
    renderer.sync_objects(&prepared, &changed).unwrap();
    renderer.render(&camera, &[]).unwrap();
    renderer.render_objects(&camera, &scene).unwrap();
    let unobstructed = readback::rgba(&renderer).unwrap();
    renderer.render(&camera, &[key]).unwrap();
    renderer.render_objects(&camera, &scene).unwrap();
    let occluded = readback::rgba(&renderer).unwrap();
    index.synchronize(&scene).unwrap();
    for (north, color) in [
        (0.0, polygon_color as fn([u8; 4]) -> bool),
        (LINE_NORTH, line_color as fn([u8; 4]) -> bool),
    ] {
        let pixel = reference_pixel(0.008, north);
        let (x, y) = (pixel[0] as usize, pixel[1] as usize);
        assert!(color(rgba_at(&unobstructed, x, y)));
        assert_eq!(rgba_at(&occluded, x, y), [86, 93, 110, 255]);
        let point = index
            .pick(&scene, 0, camera.ray(pixel).unwrap(), &surface, 25.0)
            .unwrap();
        assert!(point.position.unwrap().longitude() < MID);
        assert_eq!(point.object, None);
        println!("far reference {pixel:?}: covered by the ridge and unselectable");
    }
    assert!(pollster::block_on(scope.pop()).is_none());
}
