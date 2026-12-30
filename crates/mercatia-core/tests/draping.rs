use mercatia_core::{
    draping::{DrapeOptions, Surface, drape},
    error::{Error, Result},
    geodesy::{Geodetic, SEMI_MAJOR},
    geometry::triangulate,
    scene::ObjectId,
};
fn p(lon: f64, lat: f64) -> Geodetic {
    Geodetic::new(lon, lat, 0.0).unwrap()
}
struct Relief;
impl Surface for Relief {
    fn height(&self, point: Geodetic) -> Result<f64> {
        Ok(100.0 * (point.longitude() * std::f64::consts::PI / 0.01).cos())
    }
}
#[test]
fn ridge_and_valley_are_subdivided_and_match_independent_axis_reference() {
    let shape = triangulate(
        ObjectId(9),
        &[
            p(-0.01, -0.01),
            p(0.01, -0.01),
            p(0.01, 0.01),
            p(-0.01, 0.01),
        ],
        &[],
    )
    .unwrap();
    let mesh = drape(
        &shape,
        &Relief,
        DrapeOptions {
            max_edge_m: 80.0,
            max_error_m: 0.1,
            max_depth: 12,
            max_vertices: 1_000_000,
        },
    )
    .unwrap();
    assert!(mesh.indices.len() > 6);
    assert_eq!(mesh.id, ObjectId(9));
    let apex = glam::DVec3::new(SEMI_MAJOR + 100.0, 0.0, 0.0);
    assert!(mesh.positions.iter().any(|&v| v.distance(apex) < 0.001));
    for triangle in mesh.indices.chunks(3) {
        let center = (mesh.positions[triangle[0] as usize]
            + mesh.positions[triangle[1] as usize]
            + mesh.positions[triangle[2] as usize])
            / 3.0;
        let geographic = Geodetic::from_ecef(center).unwrap();
        assert!((geographic.height() - Relief.height(geographic).unwrap()).abs() < 0.3);
    }
}
#[test]
fn gaps_and_exhausted_subdivision_are_errors() {
    struct Gap;
    impl Surface for Gap {
        fn height(&self, _: Geodetic) -> Result<f64> {
            Err(Error::MissingCoverage)
        }
    }
    let shape = triangulate(ObjectId(1), &[p(0.0, 0.0), p(0.01, 0.0), p(0.0, 0.01)], &[]).unwrap();
    assert!(drape(&shape, &Gap, DrapeOptions::default()).is_err());
    assert!(
        drape(
            &shape,
            &Relief,
            DrapeOptions {
                max_edge_m: 0.01,
                max_depth: 0,
                ..DrapeOptions::default()
            }
        )
        .is_err()
    );
    assert!(
        drape(
            &shape,
            &Relief,
            DrapeOptions {
                max_vertices: 2,
                ..DrapeOptions::default()
            }
        )
        .is_err()
    );
}
#[test]
fn draping_does_not_fill_holes() {
    let outer = vec![
        p(-0.01, -0.01),
        p(0.01, -0.01),
        p(0.01, 0.01),
        p(-0.01, 0.01),
    ];
    let hole = vec![
        p(-0.005, -0.005),
        p(0.005, -0.005),
        p(0.005, 0.005),
        p(-0.005, 0.005),
    ];
    let shape = triangulate(ObjectId(2), &outer, &[hole]).unwrap();
    let mesh = drape(&shape, &Relief, DrapeOptions::default()).unwrap();
    for triangle in mesh.indices.chunks(3) {
        let center = (mesh.positions[triangle[0] as usize]
            + mesh.positions[triangle[1] as usize]
            + mesh.positions[triangle[2] as usize])
            / 3.0;
        assert!(
            shape
                .contains(Geodetic::from_ecef(center).unwrap())
                .unwrap()
        );
    }
}

#[test]
fn tile_surface_declares_finite_height_and_slope_bounds_for_picking() {
    use mercatia_core::{
        draping::TileSurface,
        tiles::{Coverage, Kind, Tile, TileData, TileKey},
    };
    use std::sync::Arc;
    let key = TileKey::new("bounds", "1", Kind::Height, 0, 1, 0).unwrap();
    let tile = Tile {
        bounds: key.bounds().unwrap(),
        key,
        width: 2,
        height: 2,
        data: TileData::Height(vec![10.0, 10.0, 20.0, 20.0]),
        coverage: Coverage::Exact,
        warnings: vec![],
    };
    let surface = TileSurface::new(vec![Arc::new(tile)]);
    assert_eq!(surface.height_bounds(), (10.0, 20.0));
    assert!(
        surface
            .slope_bound()
            .is_some_and(|s| s.is_finite() && s >= 0.0)
    );
    assert_eq!(surface.height(p(90.0, 0.0)).unwrap(), 15.0);
}

#[test]
fn submicrometre_roundoff_at_poles_does_not_disable_picking() {
    use mercatia_core::{
        draping::TileSurface,
        tiles::{Coverage, Kind, Tile, TileData, TileKey},
    };
    use std::sync::Arc;
    let key = TileKey::new("pole", "1", Kind::Height, 0, 1, 0).unwrap();
    let tile = Tile {
        bounds: key.bounds().unwrap(),
        key,
        width: 2,
        height: 2,
        data: TileData::Height(vec![1e-30, -1e-30, 1e-30, -1e-30]),
        coverage: Coverage::Exact,
        warnings: vec![],
    };
    assert!(
        TileSurface::new(vec![Arc::new(tile)])
            .slope_bound()
            .is_some()
    );
}
