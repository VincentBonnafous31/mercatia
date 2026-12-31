use mercatia_core::{
    camera::Viewport,
    geodesy::Geodetic,
    globe::Globe,
    scene::{Geometry, LayerId, ObjectId, Scene},
};
use mercatia_wgpu::{
    readback,
    renderer::{OUTPUT_FORMAT, RenderMode, Renderer},
    wgpu,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const SIZE: [u32; 2] = [640, 480];

fn zone(lon: f64) -> Geometry {
    let outer = [
        (lon - 0.007, 44.993),
        (lon + 0.007, 44.993),
        (lon + 0.007, 45.007),
        (lon - 0.007, 45.007),
    ]
    .map(|(lon, lat)| Geodetic::new(lon, lat, 0.0).unwrap())
    .to_vec();
    Geometry::Polygon {
        outer,
        holes: vec![],
    }
}

fn render_until_ready(renderer: &mut Renderer, globe: &mut Globe, scene_id: ObjectId) -> Vec<u8> {
    let start = Instant::now();
    loop {
        let (ready, visible) = globe.update().unwrap();
        for tile in ready {
            renderer
                .upload(tile.key, &tile.mesh, &tile.imagery)
                .unwrap();
        }
        let progress = renderer
            .render_globe(globe, &visible, 16 * 1024 * 1024)
            .unwrap();
        if !visible.is_empty()
            && renderer.object_detail_current(globe, progress.pending_batches)
            && renderer.contains_object(scene_id)
        {
            return readback::rgba(renderer).unwrap();
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "edited view did not settle"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn with_height(globe: &Globe, longitude: f64) -> Geodetic {
    let p = Geodetic::new(longitude, 45.0, 0.0).unwrap();
    p.with_height(globe.surface().sample(p).unwrap().0).unwrap()
}

fn pixel(globe: &Globe, image: &[u8], lon: f64) -> [u8; 4] {
    let [x, y] = globe
        .camera
        .project(with_height(globe, lon).to_ecef())
        .unwrap();
    let at = (y as usize * SIZE[0] as usize + x as usize) * 4;
    image[at..at + 4].try_into().unwrap()
}

#[test]
#[ignore = "requires a GPU for comparisons before and after a live edit"]
fn movement_replaces_coverage_and_preserves_a_neighbour() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rendering-edit");
    let data = root.join("data");
    if !data.exists() {
        mercatia_demo::generate::generate(&data, 1).unwrap();
    }
    let cache = std::env::var_os("MERCATIA_SNAPSHOT_CACHE")
        .map_or_else(|| root.join("cache"), PathBuf::from);
    let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
    ))
    .unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    for mode in [
        RenderMode::Geometry,
        RenderMode::Textures,
        RenderMode::Hybrid,
    ] {
        let mut globe =
            Globe::open(&data, &cache, Viewport::new(SIZE[0], SIZE[1]).unwrap()).unwrap();
        globe.focus(6.0, 45.0, 20_000.0).unwrap();
        let moving = ObjectId(1);
        let neighbour = ObjectId(2);
        let foreground = ObjectId(3);
        let layer = LayerId(1);
        let mut scene = Scene::default();
        scene.add_layer(layer).unwrap();
        scene.add_layer(LayerId(2)).unwrap();
        scene.insert(moving, layer, zone(5.96)).unwrap();
        scene.insert(neighbour, layer, zone(6.03)).unwrap();
        scene.insert(foreground, LayerId(2), zone(5.953)).unwrap();
        scene.select(Some(moving)).unwrap();
        globe.scene = scene;
        let mut renderer =
            Renderer::new(&device, &queue, SIZE, OUTPUT_FORMAT, 256 * 1024 * 1024).unwrap();
        renderer.configure_render_mode(&mut globe, mode).unwrap();
        let before = render_until_ready(&mut renderer, &mut globe, moving);
        let rgba_before = pixel(&globe, &before, 5.964);
        let neighbour_before = pixel(&globe, &before, 6.03);
        let foreground_before = pixel(&globe, &before, 5.955);
        assert!(
            rgba_before[0] > 220 && rgba_before[2] > 150,
            "{mode:?} selection colour {rgba_before:?}"
        );
        assert!(
            foreground_before[0] > 230 && foreground_before[2] < 60,
            "{mode:?} selection obscured the foreground colour {foreground_before:?}"
        );

        globe.scene.replace(moving, zone(6.08)).unwrap();
        let after = render_until_ready(&mut renderer, &mut globe, moving);
        let rgba_after = pixel(&globe, &after, 6.08);
        assert!(
            rgba_after[0] > 220 && rgba_after[2] > 150,
            "{mode:?} new selection colour {rgba_after:?}"
        );
        assert_ne!(
            pixel(&globe, &after, 5.964),
            rgba_before,
            "{mode:?} retained the old shape"
        );
        assert_eq!(
            pixel(&globe, &after, 6.03),
            neighbour_before,
            "{mode:?} changed a neighbouring shape"
        );
        assert_eq!(globe.scene.selected(), Some(moving));
        assert_eq!(pixel(&globe, &after, 5.955), foreground_before);
        for (lon, expected) in [(5.964, None), (6.08, Some(moving)), (6.03, Some(neighbour))] {
            let p = globe
                .camera
                .project(with_height(&globe, lon).to_ecef())
                .unwrap();
            assert_eq!(
                globe.point(p, false).unwrap().object,
                expected,
                "{mode:?} at {lon}"
            );
        }
    }
    assert!(pollster::block_on(scope.pop()).is_none());
}
