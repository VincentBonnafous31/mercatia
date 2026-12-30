use mercatia_core::{
    commands::{Generation, PickState, apply_pick},
    geodesy::Geodetic,
    scene::{Geometry, LayerId, ObjectId, Scene},
};
#[test]
fn stale_scene_or_view_cannot_replace_hover_or_selection() {
    let mut scene = Scene::default();
    scene.add_layer(LayerId(0)).unwrap();
    scene
        .insert(
            ObjectId(5),
            LayerId(0),
            Geometry::Point(Geodetic::new(0.0, 0.0, 0.0).unwrap()),
        )
        .unwrap();
    let now = Generation {
        scene: scene.revision(),
        view: 2,
    };
    let pick = PickState {
        generation: now,
        object: Some(ObjectId(5)),
    };
    apply_pick(&mut scene, 2, pick, false).unwrap();
    assert_eq!(scene.hovered(), Some(ObjectId(5)));
    assert_eq!(scene.selected(), None);
    assert!(apply_pick(&mut scene, 3, pick, true).is_err());
    scene
        .replace(
            ObjectId(5),
            Geometry::Point(Geodetic::new(1.0, 0.0, 0.0).unwrap()),
        )
        .unwrap();
    assert!(apply_pick(&mut scene, 2, pick, true).is_err());
    assert_eq!(scene.selected(), None);
}
