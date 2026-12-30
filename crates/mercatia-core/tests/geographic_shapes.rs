use mercatia_core::{
    geodesy::Geodetic,
    geometry::{circle, split_line, triangulate},
    scene::ObjectId,
};
fn p(lon: f64, lat: f64) -> Geodetic {
    Geodetic::new(lon, lat, 0.0).unwrap()
}
#[test]
fn dateline_fragments_keep_short_path_and_identity_in_both_directions() {
    for points in [
        vec![p(179.9, 10.0), p(-179.9, 10.0)],
        vec![p(-179.9, 10.0), p(179.9, 10.0)],
    ] {
        let fragments = split_line(ObjectId(42), &points).unwrap();
        assert_eq!(fragments.len(), 2);
        let mut width = 0.0;
        for f in fragments {
            assert_eq!(f.id, ObjectId(42));
            width += (f.points.last().unwrap()[0] - f.points[0][0]).abs();
        }
        assert!((width - 0.2).abs() < 1e-10);
    }
    assert_eq!(
        split_line(ObjectId(1), &[p(180.0, 0.0), p(180.0, 1.0)])
            .unwrap()
            .len(),
        1
    );
    let fragments =
        split_line(ObjectId(1), &[p(179.0, 0.0), p(180.0, 0.0), p(-179.0, 0.0)]).unwrap();
    assert!(fragments.iter().all(|f| f.points.len() >= 2));
}
#[test]
fn holes_and_dateline_are_preserved_by_local_triangulation() {
    let outer = vec![
        p(179.0, -1.0),
        p(-179.0, -1.0),
        p(-179.0, 1.0),
        p(179.0, 1.0),
    ];
    let hole = vec![
        p(179.5, -0.5),
        p(-179.5, -0.5),
        p(-179.5, 0.5),
        p(179.5, 0.5),
    ];
    let mesh = triangulate(ObjectId(8), &outer, std::slice::from_ref(&hole)).unwrap();
    assert_eq!(mesh.id, ObjectId(8));
    assert!(!mesh.contains(p(180.0, 0.0)).unwrap());
    assert!(mesh.contains(p(179.25, 0.0)).unwrap());
    assert!(!mesh.contains(p(0.0, 0.0)).unwrap());
    assert!(mesh.contains(p(179.0, 0.0)).unwrap());
    assert!(!mesh.indices.is_empty());
    assert!((mesh.triangle_area() - mesh.area).abs() / mesh.area < 1e-10);
    for triangle in mesh.indices.chunks(3) {
        let center = (mesh.vertices[triangle[0] as usize]
            + mesh.vertices[triangle[1] as usize]
            + mesh.vertices[triangle[2] as usize])
            / 3.0;
        assert!(
            mesh.contains(mesh.chart.unproject(center).unwrap())
                .unwrap()
        );
    }
}
#[test]
fn polar_polygon_and_invalid_topology() {
    let ring = vec![
        p(-135.0, 89.0),
        p(-45.0, 89.0),
        p(45.0, 89.0),
        p(135.0, 89.0),
    ];
    let mesh = triangulate(ObjectId(1), &ring, &[]).unwrap();
    assert!(mesh.contains(p(0.0, 90.0)).unwrap());
    assert!(!mesh.contains(p(0.0, 85.0)).unwrap());
    assert!(
        triangulate(
            ObjectId(1),
            &[p(0.0, 0.0), p(1.0, 1.0), p(0.0, 1.0), p(1.0, 0.0)],
            &[]
        )
        .is_err()
    );
    assert!(triangulate(ObjectId(1), &[p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0)], &[]).is_err());
    assert!(
        triangulate(
            ObjectId(1),
            &ring,
            &[vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)]]
        )
        .is_err()
    );
}
#[test]
fn ellipsoidal_circle_matches_equatorial_east_reference() {
    let ring = circle(p(0.0, 0.0), 1000.0, 64).unwrap();
    // At bearing 90 degrees the equatorial geodesic is exactly a longitude arc.
    let east = ring[16];
    assert!((east.longitude() - 0.008983152841195214).abs() < 1e-11);
    assert!(east.latitude().abs() < 1e-10);
    assert_eq!(ring.len(), 64);
    assert!(
        circle(p(0.0, 90.0), 1000.0, 32)
            .unwrap()
            .iter()
            .all(|p| p.latitude().is_finite())
    );
    assert!(circle(p(0.0, 0.0), -1.0, 64).is_err());
}

#[test]
fn repeated_crossings_and_exact_seam_vertices_preserve_continuity() {
    let mut line = vec![
        p(179.0, 0.0),
        p(-179.0, 1.0),
        p(-180.0, 2.0),
        p(180.0, 3.0),
        p(179.0, 4.0),
        p(-179.0, 5.0),
    ];
    for _ in 0..2 {
        let fragments = split_line(ObjectId(42), &line).unwrap();
        assert_eq!(fragments.len(), 4);
        for fragment in &fragments {
            assert_eq!(fragment.id, ObjectId(42));
            for pair in fragment.points.windows(2) {
                assert!((pair[0][0] - pair[1][0]).abs() <= 2.0);
                assert_ne!(pair[0], pair[1]);
            }
        }
        for pair in fragments.windows(2) {
            let a = pair[0].points.last().unwrap();
            let b = pair[1].points.first().unwrap();
            assert_eq!(a[0], -b[0]);
            assert_eq!(a[0].abs(), 180.0);
            assert_eq!(a[1..], b[1..]);
        }
        line.reverse();
    }
}

#[test]
fn polar_circles_and_holes_work_in_both_windings() {
    for latitude in [-90.0, 90.0] {
        let center = p(0.0, latitude);
        let outer = circle(center, 1000.0, 64).unwrap();
        let hole = circle(center, 250.0, 32).unwrap();
        for reverse in [false, true] {
            let oriented = |ring: &[Geodetic]| {
                let mut ring = ring.to_vec();
                if reverse {
                    ring.reverse();
                }
                ring
            };
            let mesh = triangulate(ObjectId(9), &oriented(&outer), &[oriented(&hole)]).unwrap();
            assert_eq!(mesh.id, ObjectId(9));
            assert!(!mesh.contains(center).unwrap());
            assert!(mesh.contains(outer[0]).unwrap());
            assert!(
                mesh.contains(circle(center, 500.0, 16).unwrap()[5])
                    .unwrap()
            );
            assert!((mesh.triangle_area() - mesh.area).abs() < 1e-8 * mesh.area);
        }
    }
}
