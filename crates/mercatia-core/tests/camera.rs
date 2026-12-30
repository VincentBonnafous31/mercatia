use glam::DVec3;
use mercatia_core::{
    camera::{Camera, Projection, Viewport},
    geodesy::Geodetic,
};

fn camera() -> Camera {
    Camera::new(
        Geodetic::new(0.0, 0.0, 0.0).unwrap(),
        1000.0,
        0.0,
        0.0,
        Viewport::new(1000, 1000).unwrap(),
        Projection::new(90.0, 0.1, 50_000_000.0).unwrap(),
    )
    .unwrap()
}
#[test]
fn independent_center_and_edge_rays() {
    let c = camera();
    let center = c.ray([500.0, 500.0]).unwrap();
    assert!((center.direction + DVec3::X).length() < 1e-12);
    assert!((center.origin - DVec3::new(6379137.0, 0.0, 0.0)).length() < 1e-8);
    let right = c.ray([1000.0, 500.0]).unwrap();
    assert!((right.direction - DVec3::new(-1.0, 1.0, 0.0).normalize()).length() < 1e-12);
    let top = c.ray([500.0, 0.0]).unwrap();
    assert!((top.direction - DVec3::new(-1.0, 0.0, 1.0).normalize()).length() < 1e-12);
    assert_eq!(
        c.project(DVec3::new(6378137.0, 0.0, 0.0)).unwrap(),
        [500.0, 500.0]
    );
    assert!(c.project(c.eye() + DVec3::X).is_none());
}
#[test]
fn invalid_volume_size_and_navigation_are_atomic() {
    assert!(Viewport::new(0, 100).is_err());
    for (f, n, z) in [
        (0.0, 0.1, 100.0),
        (180.0, 0.1, 100.0),
        (60.0, 0.0, 100.0),
        (60.0, 1.0, 1.0),
        (f64::NAN, 0.1, 100.0),
    ] {
        assert!(Projection::new(f, n, z).is_err());
    }
    let mut c = camera();
    let generation = c.generation();
    assert!(c.navigate(f64::NAN, 0.0, 1.0, 0.0).is_err());
    assert_eq!(c.generation(), generation);
    c.navigate(10.0, 5.0, 0.5, 20.0).unwrap();
    assert_eq!(c.generation(), generation + 1);
    assert!(c.eye().is_finite());
    assert!(c.ray([f64::NAN, 0.0]).is_err());
    c.resize(Viewport::new(1920, 1080).unwrap()).unwrap();
    assert_eq!(c.generation(), generation + 2);
}
#[test]
fn pole_frames_and_centimetre_projection() {
    for lat in [-90.0, 90.0] {
        let c = Camera::new(
            Geodetic::new(0.0, lat, 0.0).unwrap(),
            1000.0,
            42.0,
            30.0,
            Viewport::new(800, 600).unwrap(),
            Projection::new(60.0, 0.1, 50_000_000.0).unwrap(),
        )
        .unwrap();
        assert!(c.ray([400.0, 300.0]).unwrap().direction.is_finite());
    }
    let c = camera();
    let p = c.project(DVec3::new(6378137.0, 0.02, 0.0)).unwrap();
    assert!((p[0] - 500.01).abs() < 1e-9);
}
