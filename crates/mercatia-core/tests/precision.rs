use glam::DVec3;
use mercatia_core::{
    camera::{Camera, Projection, Viewport},
    draping::Surface,
    error::Result,
    geodesy::Geodetic,
    pick_result::PickCoverage,
    picking::PickIndex,
    scene::{Geometry, LayerId, ObjectId, Scene},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    viewport: [u32; 2],
    distance_m: f64,
    vertical_fov_deg: f64,
    markers: Vec<Marker>,
}

#[derive(Deserialize)]
struct Marker {
    id: u64,
    pixel: [f64; 2],
    geodetic_deg: [f64; 2],
    ecef_m: [f64; 3],
}

struct Ellipsoid;

impl Surface for Ellipsoid {
    fn height(&self, _: Geodetic) -> Result<f64> {
        Ok(0.0)
    }
    fn slope_bound(&self) -> Option<f64> {
        Some(0.0)
    }
    fn height_bounds(&self) -> (f64, f64) {
        (0.0, 0.0)
    }
}

#[test]
fn nadir_ground_calculation_and_selection_match_independent_references() {
    let fixture: Fixture =
        serde_json::from_str(include_str!("../../../fixtures/s5/precision.json")).unwrap();
    assert!(fixture.markers.len() >= 10);
    let [w, h] = fixture.viewport;
    let camera = Camera::new(
        Geodetic::new(0.0, 0.0, 0.0).unwrap(),
        fixture.distance_m,
        0.0,
        0.0,
        Viewport::new(w, h).unwrap(),
        Projection::new(fixture.vertical_fov_deg, 0.1, 1000.0).unwrap(),
    )
    .unwrap();
    let metres_per_pixel = 2.0 * fixture.distance_m * camera.projection().tangent() / f64::from(h);
    assert!(metres_per_pixel <= 0.05);
    let mut scene = Scene::default();
    let layer = LayerId(0);
    scene.add_layer(layer).unwrap();
    let points: Vec<_> = fixture
        .markers
        .iter()
        .map(|marker| {
            let [lon, lat] = marker.geodetic_deg;
            let point = Geodetic::new(lon, lat, 0.0).unwrap();
            scene
                .insert(ObjectId(marker.id), layer, Geometry::Point(point))
                .unwrap();
            point
        })
        .collect();
    let mut index = PickIndex::default();
    index.synchronize(&scene).unwrap();
    let (mut max_calculation, mut max_selection, mut max_projection) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (marker, point) in fixture.markers.iter().zip(points) {
        let expected = DVec3::from_array(marker.ecef_m);
        // Y/Z are the east/north axes of the equatorial control site.
        let horizontal_error = |actual: DVec3| (actual.y - expected.y).hypot(actual.z - expected.z);
        let calculation = horizontal_error(point.to_ecef());
        let pixel = camera.project(point.to_ecef()).unwrap();
        let projection = (pixel[0] - marker.pixel[0]).hypot(pixel[1] - marker.pixel[1]);
        let result = index
            .pick(
                &scene,
                camera.generation(),
                camera.ray(marker.pixel).unwrap(),
                &Ellipsoid,
                0.1,
            )
            .unwrap();
        assert_eq!(result.coverage, PickCoverage::Available);
        assert_eq!(result.object, Some(ObjectId(marker.id)));
        let selection = horizontal_error(result.position.unwrap().to_ecef());
        assert!(
            calculation <= 0.10 && selection <= 0.10 && projection <= 1.0,
            "marker {}: calculation={calculation} m, selection={selection} m, projection={projection} px",
            marker.id
        );
        max_calculation = max_calculation.max(calculation);
        max_selection = max_selection.max(selection);
        max_projection = max_projection.max(projection);
    }
    println!(
        "{} markers at {metres_per_pixel:.5} m/px: calculation {max_calculation:.9} m, selection {max_selection:.9} m, CPU projection {max_projection:.9} px",
        fixture.markers.len()
    );
}
