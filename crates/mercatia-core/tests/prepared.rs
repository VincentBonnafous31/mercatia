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
fn polygon(lon: f64) -> Geometry {
    Geometry::Polygon {
        outer: vec![
            (lon, 1.0),
            (lon + 0.001, 1.0),
            (lon + 0.001, 1.001),
            (lon, 1.001),
        ]
        .into_iter()
        .map(|(x, y)| Geodetic::new(x, y, 0.0).unwrap())
        .collect(),
        holes: vec![],
    }
}
#[test]
fn batches_preserve_source_ids_and_only_changed_tiles_are_invalidated() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    scene.insert(ObjectId(1), LayerId(1), polygon(1.0)).unwrap();
    scene
        .insert(ObjectId(2), LayerId(1), polygon(1.01))
        .unwrap();
    scene
        .insert(ObjectId(3), LayerId(1), polygon(30.0))
        .unwrap();
    let mut prepared = PreparedScene::default();
    let changed = prepared
        .update(&scene, &Flat, 0, DrapeOptions::default())
        .unwrap();
    assert!(changed.len() >= 2);
    assert!(
        prepared
            .update(&scene, &Flat, 0, DrapeOptions::default())
            .unwrap()
            .is_empty()
    );
    let original_far = prepared
        .batches()
        .find(|batch| batch.object_ids.contains(&ObjectId(3)))
        .unwrap()
        .revision;
    scene.replace(ObjectId(1), polygon(2.0)).unwrap();
    let changed = prepared
        .update(&scene, &Flat, 0, DrapeOptions::default())
        .unwrap();
    assert!(!changed.is_empty());
    assert_eq!(
        prepared
            .batches()
            .find(|batch| batch.object_ids.contains(&ObjectId(3)))
            .unwrap()
            .revision,
        original_far
    );
    let ids: std::collections::HashSet<_> = prepared
        .batches()
        .flat_map(|batch| batch.object_ids.iter().copied())
        .collect();
    assert_eq!(ids.len(), 3);
    for batch in prepared.batches() {
        assert!(
            batch
                .vertices
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
    }
}

#[test]
fn render_line_width_invalidates_batches_without_changing_source_geometry() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    let points = vec![
        Geodetic::new(179.99, 10.08, 0.0).unwrap(),
        Geodetic::new(-179.99, 10.08, 0.0).unwrap(),
    ];
    scene
        .insert(ObjectId(7), LayerId(1), Geometry::Line(points.clone()))
        .unwrap();
    let mut prepared = PreparedScene::default();
    let options = DrapeOptions {
        max_edge_m: 512.0,
        max_error_m: 16.0,
        ..Default::default()
    };
    prepared.update(&scene, &Flat, 0, options).unwrap();
    assert!(
        !prepared
            .update_with_line_width(&scene, &Flat, 0, options, 128.0)
            .unwrap()
            .is_empty()
    );
    assert!(
        prepared
            .update_with_line_width(&scene, &Flat, 0, options, 128.0)
            .unwrap()
            .is_empty()
    );
    let camera = mercatia_core::camera::Camera::new(
        Geodetic::new(180.0, 10.08, 0.0).unwrap(),
        80_000.0,
        0.0,
        0.0,
        mercatia_core::camera::Viewport::new(1280, 720).unwrap(),
        mercatia_core::camera::Projection::new(45.0, 0.1, 100_000_000.0).unwrap(),
    )
    .unwrap();
    let ys: Vec<_> = prepared
        .batches()
        .flat_map(|batch| {
            let camera = &camera;
            batch.vertices.iter().map(move |vertex| {
                let local = vertex.position.map(f64::from);
                camera
                    .project(batch.origin + glam::DVec3::from_array(local))
                    .unwrap()[1]
            })
        })
        .collect();
    let span = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - ys.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(span > 1.0, "subpixel line width: {span}");
    let Geometry::Line(actual) = scene.object(ObjectId(7)).unwrap().geometry() else {
        panic!("changed source type")
    };
    assert_eq!(actual, &points);
    for width in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            prepared
                .update_with_line_width(&scene, &Flat, 0, options, width)
                .is_err()
        );
    }
    assert!(
        prepared
            .update_with_line_width(&scene, &Flat, 0, options, 128.0)
            .unwrap()
            .is_empty()
    );
}
