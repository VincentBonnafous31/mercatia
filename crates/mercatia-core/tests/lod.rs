use mercatia_core::{
    camera::{Camera, Projection, Viewport},
    geodesy::Geodetic,
    lod::{DetailSelector, LodBudget},
    scene::{Geometry, LayerId, ObjectId, Scene},
};

fn camera_metres_per_pixel(pixel: f64) -> Camera {
    let projection = Projection::new(45.0, 0.1, 100_000_000.0).unwrap();
    Camera::new(
        Geodetic::new(0.0, 0.0, 0.0).unwrap(),
        pixel * 500.0 / projection.tangent(),
        0.0,
        0.0,
        Viewport::new(1000, 1000).unwrap(),
        projection,
    )
    .unwrap()
}

#[test]
fn navigation_hysteresis_keeps_local_detail_and_restores_the_stationary_level() {
    let mut selector = DetailSelector::new(LodBudget::new(300, 900).unwrap());
    let first = selector.select(&camera_metres_per_pixel(3.9), true);
    let across_boundary = selector.select(&camera_metres_per_pixel(4.1), true);
    assert_eq!(first, across_boundary);
    assert_eq!(first.vertex_limit(), 300);
    assert!(first.options(false).max_edge_m > first.options(true).max_edge_m);
    let beyond_margin = selector.select(&camera_metres_per_pixel(4.6), true);
    assert!(beyond_margin.options(true).max_edge_m > first.options(true).max_edge_m);
    let stopped = selector.select(&camera_metres_per_pixel(4.1), false);
    assert_eq!(stopped.vertex_limit(), 900);
    assert_eq!(stopped.options(false), stopped.options(true));
    assert_eq!(stopped.options(false).max_edge_m, 32.0);
    assert!(LodBudget::new(2, 900).is_err());
    assert!(LodBudget::new(901, 900).is_err());
}

#[test]
fn source_and_field_counts_are_independent_of_budget_and_selection() {
    let mut scene = Scene::default();
    let layer = LayerId(0);
    scene.add_layer(layer).unwrap();
    for (id, longitude) in [(1, 0.0), (2, 178.0), (3, 0.001)] {
        scene
            .insert(
                ObjectId(id),
                layer,
                Geometry::Point(Geodetic::new(longitude, 0.0, 0.0).unwrap()),
            )
            .unwrap();
    }
    scene.select(Some(ObjectId(2))).unwrap();
    let counts = mercatia_core::lod::field_counts(&scene, &camera_metres_per_pixel(4.0));
    assert_eq!(counts.source.objects, 3);
    assert_eq!(counts.source.vertices, 3);
    assert_eq!(counts.in_field.objects, 2);
    assert_eq!(counts.in_field.vertices, 2);
}
