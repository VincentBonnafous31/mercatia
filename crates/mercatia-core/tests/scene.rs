use mercatia_core::{
    geodesy::Geodetic,
    scene::{Geometry, LayerId, ObjectId, Scene},
};
fn point(lon: f64) -> Geometry {
    Geometry::Point(Geodetic::new(lon, 0.0, 0.0).unwrap())
}
#[test]
fn identities_revisions_and_failures_are_atomic() {
    let mut scene = Scene::default();
    let id = ObjectId(7);
    scene.add_layer(LayerId(1)).unwrap();
    scene.insert(id, LayerId(1), point(0.0)).unwrap();
    let revision = scene.revision();
    assert!(scene.insert(id, LayerId(1), point(1.0)).is_err());
    assert_eq!(scene.revision(), revision);
    scene.select(Some(id)).unwrap();
    scene.hover(Some(id)).unwrap();
    scene.replace(id, point(2.0)).unwrap();
    assert_eq!(scene.selected(), Some(id));
    assert_eq!(scene.object(id).unwrap().revision(), 2);
    assert_eq!(scene.revision(), revision + 1);
    assert!(scene.replace(ObjectId(8), point(4.0)).is_err());
    assert_eq!(scene.revision(), revision + 1);
    scene.hover(None).unwrap();
    assert_eq!(scene.selected(), Some(id));
    scene.select(None).unwrap();
    assert_eq!(scene.selected(), None);
}
#[test]
fn invalid_geometries_layers_and_source_names_are_rejected() {
    let mut scene = Scene::default();
    assert!(scene.insert(ObjectId(1), LayerId(1), point(0.0)).is_err());
    scene.add_layer(LayerId(1)).unwrap();
    assert!(scene.add_layer(LayerId(1)).is_err());
    assert!(
        scene
            .insert(ObjectId(1), LayerId(1), Geometry::Line(vec![]))
            .is_err()
    );
    assert!(
        scene
            .insert(
                ObjectId(1),
                LayerId(1),
                Geometry::Polygon {
                    outer: vec![Geodetic::new(0.0, 0.0, 0.0).unwrap(); 3],
                    holes: vec![]
                }
            )
            .is_err()
    );
    scene.add_source("terrain-v1".into()).unwrap();
    assert!(scene.add_source("terrain-v1".into()).is_err());
    assert!(scene.add_source(String::new()).is_err());
}

#[test]
fn rendering_subset_preserves_source_revision_and_selection() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(1)).unwrap();
    scene.insert(ObjectId(1), LayerId(1), point(0.0)).unwrap();
    scene.insert(ObjectId(2), LayerId(1), point(1.0)).unwrap();
    scene.replace(ObjectId(1), point(2.0)).unwrap();
    scene.select(Some(ObjectId(1))).unwrap();
    let subset = scene.subset(|object| object.id() == ObjectId(1));
    assert_eq!(subset.object(ObjectId(1)).unwrap().revision(), 2);
    assert_eq!(subset.revision(), scene.revision());
    assert_eq!(subset.selected(), Some(ObjectId(1)));
    assert!(subset.object(ObjectId(2)).is_none());
    assert_eq!(scene.objects().count(), 2);
}
