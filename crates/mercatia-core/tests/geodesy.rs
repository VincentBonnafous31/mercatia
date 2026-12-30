use glam::DVec3;
use mercatia_core::geodesy::{Geodetic, local_f32};

#[test]
fn wgs84_axes_and_epsg_reference() {
    for (lon, lat, h, expected) in [
        (0.0, 0.0, 0.0, DVec3::new(6378137.0, 0.0, 0.0)),
        (90.0, 0.0, 100.0, DVec3::new(0.0, 6378237.0, 0.0)),
        (0.0, 90.0, 0.0, DVec3::new(0.0, 0.0, 6356752.314245179)),
        (0.0, -90.0, 0.0, DVec3::new(0.0, 0.0, -6356752.314245179)),
        // Independent EPSG 9602 North Sea example, millimetre-rounded in PROJ/SIS.
        (
            2.12955,
            53.0 + 48.0 / 60.0 + 33.82 / 3600.0,
            73.0,
            DVec3::new(3771793.968, 140253.342, 5124304.349),
        ),
    ] {
        let p = Geodetic::new(lon, lat, h).unwrap();
        assert!((p.to_ecef() - expected).length() < 0.001);
        let back = Geodetic::from_ecef(expected).unwrap();
        assert!((back.latitude() - lat).abs() < 1e-8);
        assert!((back.height() - h).abs() < 0.001);
        if lat.abs() < 90.0 {
            assert!((back.longitude() - lon).abs() < 1e-8);
        }
    }
}

#[test]
fn invalid_inputs_and_dateline_normalization() {
    for (lon, lat, h) in [
        (0.0, 91.0, 0.0),
        (f64::NAN, 0.0, 0.0),
        (0.0, 0.0, f64::INFINITY),
        (0.0, f64::NEG_INFINITY, 0.0),
    ] {
        assert!(Geodetic::new(lon, lat, h).is_err());
    }
    assert!(Geodetic::from_ecef(DVec3::ZERO).is_err());
    assert!(Geodetic::from_ecef(DVec3::splat(f64::NAN)).is_err());
    assert_eq!(Geodetic::new(180.0, 0.0, 0.0).unwrap().longitude(), -180.0);
    assert!((Geodetic::new(540.1, 0.0, 0.0).unwrap().longitude() + 179.9).abs() < 1e-10);
}

#[test]
fn subtract_global_origin_before_reducing_precision() {
    let origin = DVec3::new(6378137.0, 0.0, 0.0);
    let point = origin + DVec3::new(0.025, -0.02, 0.01);
    let local = local_f32(point, origin).unwrap();
    assert!((f64::from(local[0]) - 0.025).abs() < 1e-8);
    assert!(local_f32(DVec3::splat(f64::MAX), DVec3::ZERO).is_err());
}

#[test]
fn inverse_is_stable_near_poles_and_at_orbital_altitudes() {
    for lat in [-89.999999, -45.0, 0.0, 45.0, 89.999999] {
        for h in [-1000.0, 0.0, 700_000.0, 36_000_000.0] {
            let original = Geodetic::new(179.99, lat, h).unwrap();
            let recovered = Geodetic::from_ecef(original.to_ecef()).unwrap();
            assert!((recovered.to_ecef() - original.to_ecef()).length() < 1e-4);
        }
    }
}
