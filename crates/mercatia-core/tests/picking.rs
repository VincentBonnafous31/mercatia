use glam::DVec3;
use mercatia_core::{
    camera::Ray,
    draping::Surface,
    error::{Error, Result},
    geodesy::{Geodetic, SEMI_MAJOR},
    picking::{PickIndex, intersect_surface},
    scene::{Geometry, LayerId, ObjectId, Scene},
};
struct Flat;
impl Surface for Flat {
    fn height(&self, _: Geodetic) -> Result<f64> {
        Ok(0.0)
    }
    fn slope_bound(&self) -> Option<f64> {
        Some(0.0)
    }
}
fn p(lon: f64, lat: f64) -> Geodetic {
    Geodetic::new(lon, lat, 0.0).unwrap()
}
fn ray() -> Ray {
    Ray {
        origin: DVec3::new(SEMI_MAJOR + 1000.0, 0.0, 0.0),
        direction: -DVec3::X,
    }
}
#[test]
fn independent_ground_intersection_and_far_side_rejection() {
    let hit = intersect_surface(ray(), &Flat).unwrap().unwrap();
    assert!(hit.to_ecef().distance(DVec3::new(SEMI_MAJOR, 0.0, 0.0)) < 0.01);
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    scene
        .insert(ObjectId(1), LayerId(1), Geometry::Point(p(180.0, 0.0)))
        .unwrap();
    let mut index = PickIndex::default();
    index.synchronize(&scene).unwrap();
    assert_eq!(
        index.pick(&scene, 0, ray(), &Flat, 10.0).unwrap().object,
        None
    );
    scene
        .insert(ObjectId(2), LayerId(1), Geometry::Point(p(0.0, 0.0)))
        .unwrap();
    index.synchronize(&scene).unwrap();
    assert_eq!(
        index.pick(&scene, 0, ray(), &Flat, 10.0).unwrap().object,
        Some(ObjectId(2))
    );
    assert!(
        intersect_surface(
            Ray {
                direction: DVec3::X,
                ..ray()
            },
            &Flat
        )
        .unwrap()
        .is_none()
    );
}
#[test]
fn holes_and_foremost_layer_then_smallest_id() {
    let outer = vec![p(-0.1, -0.1), p(0.1, -0.1), p(0.1, 0.1), p(-0.1, 0.1)];
    let hole = vec![
        p(-0.01, -0.01),
        p(0.01, -0.01),
        p(0.01, 0.01),
        p(-0.01, 0.01),
    ];
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    scene.add_layer(LayerId(2)).unwrap();
    scene
        .insert(
            ObjectId(3),
            LayerId(1),
            Geometry::Polygon {
                outer: outer.clone(),
                holes: vec![hole],
            },
        )
        .unwrap();
    let mut index = PickIndex::default();
    index.synchronize(&scene).unwrap();
    assert_eq!(
        index.pick(&scene, 0, ray(), &Flat, 5.0).unwrap().object,
        None
    );
    for id in [5, 4] {
        scene
            .insert(
                ObjectId(id),
                LayerId(2),
                Geometry::Polygon {
                    outer: outer.clone(),
                    holes: vec![],
                },
            )
            .unwrap();
    }
    scene
        .insert(
            ObjectId(1),
            LayerId(1),
            Geometry::Polygon {
                outer,
                holes: vec![],
            },
        )
        .unwrap();
    index.synchronize(&scene).unwrap();
    assert_eq!(
        index.pick(&scene, 0, ray(), &Flat, 5.0).unwrap().object,
        Some(ObjectId(4))
    );
}
#[test]
fn local_index_update_preserves_neighbours_and_releases_old_location() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    let zone = |lon: f64| Geometry::Polygon {
        outer: vec![
            p(lon - 0.001, -0.001),
            p(lon + 0.001, -0.001),
            p(lon + 0.001, 0.001),
            p(lon - 0.001, 0.001),
        ],
        holes: vec![],
    };
    scene.insert(ObjectId(1), LayerId(1), zone(0.0)).unwrap();
    scene
        .insert(ObjectId(2), LayerId(1), Geometry::Point(p(10.0, 0.0)))
        .unwrap();
    scene.select(Some(ObjectId(1))).unwrap();
    let mut index = PickIndex::default();
    assert_eq!(index.synchronize(&scene).unwrap(), 2);
    scene.replace(ObjectId(1), zone(1.0)).unwrap();
    assert!(index.pick(&scene, 0, ray(), &Flat, 5.0).is_err());
    assert_eq!(index.synchronize(&scene).unwrap(), 1);
    assert_eq!(
        index.pick(&scene, 0, ray(), &Flat, 5.0).unwrap().object,
        None
    );
    assert_eq!(scene.selected(), Some(ObjectId(1)));
    let ray_at = |lon| Ray {
        origin: p(lon, 0.0).with_height(1000.0).unwrap().to_ecef(),
        direction: (p(lon, 0.0).to_ecef() - p(lon, 0.0).with_height(1000.0).unwrap().to_ecef())
            .normalize(),
    };
    assert_eq!(
        index
            .pick(&scene, 0, ray_at(1.0), &Flat, 5.0)
            .unwrap()
            .object,
        Some(ObjectId(1))
    );
    assert_eq!(
        index
            .pick(&scene, 0, ray_at(10.0), &Flat, 5.0)
            .unwrap()
            .object,
        Some(ObjectId(2))
    );
    assert_eq!(scene.object(ObjectId(2)).unwrap().revision(), 1);
}

#[test]
fn dateline_polygon_keeps_identity_and_hole_with_independent_hover_and_click() {
    let mut scene = Scene::default();
    let layer = LayerId(1);
    scene.add_layer(layer).unwrap();
    let ring = |w, e, y: f64| vec![p(w, -y), p(e, -y), p(e, y), p(w, y)];
    scene
        .insert(
            ObjectId(6),
            layer,
            Geometry::Polygon {
                outer: ring(179.9, -179.9, 0.05),
                holes: vec![ring(179.97, -179.97, 0.02)],
            },
        )
        .unwrap();
    scene
        .insert(
            ObjectId(7),
            layer,
            Geometry::Line(vec![p(179.9, 0.08), p(-179.9, 0.08)]),
        )
        .unwrap();
    let mut index = PickIndex::default();
    index.synchronize(&scene).unwrap();
    let pick = |scene: &Scene, lon, lat, view| {
        let ground = p(lon, lat);
        let origin = ground.with_height(80_000.0).unwrap().to_ecef();
        index
            .pick(
                scene,
                view,
                Ray {
                    origin,
                    direction: (ground.to_ecef() - origin).normalize(),
                },
                &Flat,
                50.0,
            )
            .unwrap()
    };
    let first = pick(&scene, 179.94, 0.0, 1);
    assert_eq!(first.object, Some(ObjectId(6)));
    first.apply(&mut scene, 1, true).unwrap();
    assert_eq!(pick(&scene, -179.94, 0.0, 2).object, Some(ObjectId(6)));
    for lon in [179.95, -179.95] {
        let hover = pick(&scene, lon, 0.08, 2);
        assert_eq!(hover.object, Some(ObjectId(7)));
        hover.apply(&mut scene, 2, false).unwrap();
        assert_eq!(scene.hovered(), Some(ObjectId(7)));
        assert_eq!(scene.selected(), Some(ObjectId(6)));
    }
    let hole = pick(&scene, 180.0, 0.0, 2);
    assert_eq!(hole.object, None);
    hole.apply(&mut scene, 2, true).unwrap();
    assert_eq!(scene.selected(), None);
}
#[test]
fn invalid_rays_and_missing_terrain_never_invent_ground() {
    struct Gap;
    impl Surface for Gap {
        fn height(&self, _: Geodetic) -> Result<f64> {
            Err(Error::MissingCoverage)
        }
        fn slope_bound(&self) -> Option<f64> {
            Some(1.0)
        }
    }
    assert!(intersect_surface(ray(), &Gap).is_err());
    assert!(
        intersect_surface(
            Ray {
                direction: DVec3::ZERO,
                ..ray()
            },
            &Flat
        )
        .is_err()
    );
}
#[test]
fn ridge_occludes_geometry_behind_it() {
    struct Ridge;
    impl Surface for Ridge {
        fn height(&self, p: Geodetic) -> Result<f64> {
            Ok(500.0 * (-(p.longitude() / 0.001).powi(2)).exp())
        }
        fn slope_bound(&self) -> Option<f64> {
            Some(5.0)
        }
    }
    let origin = p(-0.01, 0.0).with_height(100.0).unwrap().to_ecef();
    let destination = p(0.01, 0.0).to_ecef();
    let hit = intersect_surface(
        Ray {
            origin,
            direction: (destination - origin).normalize(),
        },
        &Ridge,
    )
    .unwrap()
    .unwrap();
    assert!(hit.longitude() < 0.0);
}
