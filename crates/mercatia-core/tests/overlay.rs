use mercatia_core::{
    geodesy::Geodetic,
    overlay::{Sector, SectorContent, prepare_sector},
    scene::{Geometry, LayerId, ObjectId, Scene},
};

fn polygon(outer: &[(f64, f64)], holes: &[&[(f64, f64)]]) -> Geometry {
    let ring = |points: &[(f64, f64)]| {
        points
            .iter()
            .map(|&(x, y)| Geodetic::new(x, y, 0.0).unwrap())
            .collect()
    };
    Geometry::Polygon {
        outer: ring(outer),
        holes: holes.iter().map(|points| ring(points)).collect(),
    }
}

fn has_pixel(tile: &SectorContent, sector: Sector, lon: f64, lat: f64) -> bool {
    let [w, s, e, n] = sector.bounds();
    let p = glam::Vec2::new(((lon - w) / (e - w)) as f32, ((n - lat) / (n - s)) as f32);
    tile.vertices.as_chunks::<3>().0.iter().any(|tri| {
        let [a, b, c] = tri.each_ref().map(|v| glam::Vec2::from_array(v.uv));
        let edges = [
            (b - a).perp_dot(p - a),
            (c - b).perp_dot(p - b),
            (a - c).perp_dot(p - c),
        ];
        edges.iter().all(|&d| d >= 0.0) || edges.iter().all(|&d| d <= 0.0)
    })
}

#[test]
fn antimeridian_fragments_preserve_a_hole_and_source_identity() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    scene
        .insert(
            ObjectId(5),
            LayerId(1),
            polygon(
                &[(179.0, 9.0), (-179.0, 9.0), (-179.0, 11.0), (179.0, 11.0)],
                &[&[(179.7, 9.7), (179.7, 10.3), (-179.7, 10.3), (-179.7, 9.7)]],
            ),
        )
        .unwrap();
    for (x, lon, hole) in [(0, -179.4, -179.9), (1, 179.4, 179.9)] {
        let sector = Sector::new(0, x, 0).unwrap();
        let content = prepare_sector(&scene, sector, None, 9_000).unwrap();
        assert!(content.objects.contains(&ObjectId(5)));
        assert!(has_pixel(&content, sector, lon, 10.0));
        assert!(!has_pixel(&content, sector, hole, 10.0));
        assert!(!has_pixel(&content, sector, lon.signum(), 10.0));
    }
}

#[test]
fn moving_a_source_empties_the_old_sector_and_keeps_its_identity() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    scene
        .insert(
            ObjectId(8),
            LayerId(1),
            Geometry::Point(Geodetic::new(-8.0, 10.0, 0.0).unwrap()),
        )
        .unwrap();
    scene.select(Some(ObjectId(8))).unwrap();
    let old = Sector::new(0, 0, 0).unwrap();
    let new = Sector::new(0, 1, 0).unwrap();
    assert!(old.may_contain(scene.object(ObjectId(8)).unwrap()));
    assert!(
        !prepare_sector(&scene, old, None, 100)
            .unwrap()
            .vertices
            .is_empty()
    );
    scene
        .replace(
            ObjectId(8),
            Geometry::Point(Geodetic::new(8.0, 10.0, 0.0).unwrap()),
        )
        .unwrap();
    assert!(
        prepare_sector(&scene, old, None, 100)
            .unwrap()
            .vertices
            .is_empty()
    );
    assert!(
        prepare_sector(&scene, new, None, 100)
            .unwrap()
            .objects
            .contains(&ObjectId(8))
    );
    assert_eq!(scene.selected(), Some(ObjectId(8)));
}

#[test]
fn ancestor_transform_and_rejection_are_exact() {
    let child = Sector::new(3, 14, 2).unwrap();
    let parent = Sector::new(1, 3, 0).unwrap();
    assert_eq!(child.transform(parent), Some([0.5, 0.5, 0.25, 0.25]));
    assert_eq!(child.parent().unwrap().parent(), Some(parent));
    assert_eq!(child.transform(Sector::new(1, 2, 0).unwrap()), None);
    assert!(Sector::new(25, 0, 0).is_err());
}

#[test]
fn close_nadir_detail_refines_objects_independently_of_the_terrain() {
    use mercatia_core::camera::{Camera, Projection, Viewport};
    let camera = Camera::new(
        Geodetic::new(0.0, 0.0, 0.0).unwrap(),
        30.0,
        0.0,
        0.0,
        Viewport::new(1280, 720).unwrap(),
        Projection::new(45.0, 0.1, 100_000.0).unwrap(),
    )
    .unwrap();
    let terrain = Sector::new(16, 1 << 16, (1 << 15) - 1).unwrap();
    let detail = terrain.detail_regions(&camera, 64);
    assert!(detail.len() > 1 && detail.len() <= 64);
    assert!(
        detail
            .iter()
            .all(|region| region.transform(terrain).is_some()
                && region.bounds()[2] - region.bounds()[0] < 0.00015)
    );
    assert_eq!(terrain.detail_regions(&camera, 1), [terrain]);
}
