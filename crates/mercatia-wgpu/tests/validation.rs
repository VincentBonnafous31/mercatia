use mercatia_wgpu::{
    renderer::{OUTPUT_FORMAT, Renderer},
    wgpu,
};
#[test]
#[ignore = "requires a native GPU adapter; run explicitly in the S5 protocol"]
fn invalid_targets_formats_devices_and_resize_return_errors() {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    assert!(Renderer::new(&device, &queue, [0, 100], OUTPUT_FORMAT, 100_000).is_err());
    assert!(
        Renderer::new(
            &device,
            &queue,
            [100, 100],
            wgpu::TextureFormat::Bgra8Unorm,
            100_000
        )
        .is_err()
    );
    assert!(Renderer::new(&device, &queue, [100, 100], OUTPUT_FORMAT, 1).is_err());
    let mut renderer =
        Renderer::new(&device, &queue, [100, 100], OUTPUT_FORMAT, 1_000_000).unwrap();
    assert!(!renderer.resize(&device, [100, 100]).unwrap());
    assert!(renderer.resize(&device, [200, 100]).unwrap());
    assert_eq!(renderer.size(), [200, 100]);
    assert!(renderer.resize(&device, [0, 100]).is_err());
    assert_eq!(renderer.size(), [200, 100]);
    let (other, _) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    assert!(renderer.resize(&other, [100, 100]).is_err());
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
#[ignore = "requires a native GPU adapter for bounded buffer transfers"]
fn object_batch_changes_are_applied_over_multiple_frames() {
    use mercatia_core::{
        draping::{DrapeOptions, Surface},
        error::Result,
        geodesy::Geodetic,
        prepared::PreparedScene,
        scene::{Geometry, LayerId, ObjectId, Scene},
    };

    struct Flat;
    impl Surface for Flat {
        fn height(&self, _: Geodetic) -> Result<f64> {
            Ok(0.0)
        }
    }

    let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
    ))
    .unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer =
        Renderer::new(&device, &queue, [100, 100], OUTPUT_FORMAT, 1_000_000).unwrap();
    let mut scene = Scene::default();
    let layer = LayerId(0);
    scene.add_layer(layer).unwrap();
    let triangle = |lon| Geometry::Polygon {
        outer: [(lon, 0.1), (lon + 0.00005, 0.1), (lon, 0.10005)]
            .map(|(lon, lat)| Geodetic::new(lon, lat, 0.0).unwrap())
            .to_vec(),
        holes: vec![],
    };
    scene.insert(ObjectId(1), layer, triangle(1.0)).unwrap();
    scene.insert(ObjectId(2), layer, triangle(2.0)).unwrap();
    scene.select(Some(ObjectId(1))).unwrap();
    let mut prepared = PreparedScene::default();
    let changed = prepared
        .update(&scene, &Flat, 1, DrapeOptions::default())
        .unwrap();
    let first = renderer
        .sync_objects_bounded(&prepared, &changed, 240)
        .unwrap();
    assert_eq!(first.pending_batches, 1);
    assert!(first.bytes <= 240);
    assert!(renderer.contains_object(ObjectId(1)));
    assert_eq!(renderer.object_counts().objects, 1);
    let second = renderer.sync_objects_bounded(&prepared, &[], 240).unwrap();
    assert_eq!(second.pending_batches, 0);
    assert_eq!(renderer.object_counts().objects, 2);
    scene.replace(ObjectId(1), triangle(3.0)).unwrap();
    let changed = prepared
        .update(&scene, &Flat, 1, DrapeOptions::default())
        .unwrap();
    assert_eq!(changed.len(), 2);
    let edit = renderer
        .sync_objects_bounded(&prepared, &changed, 240)
        .unwrap();
    assert_eq!(edit.pending_batches, 0);
    assert_eq!(edit.bytes, first.bytes);
    assert_eq!(renderer.object_counts().objects, 2);
    assert_eq!(scene.selected(), Some(ObjectId(1)));
    assert!(pollster::block_on(scope.pop()).is_none());
}
