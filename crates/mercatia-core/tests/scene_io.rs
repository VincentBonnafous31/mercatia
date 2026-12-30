use mercatia_core::scene_io::parse_scene;
#[test]
fn scene_documents_validate_coordinates_geometry_and_identity() {
    let source = r#"{"schema_version":1,"layers":[1],"objects":[{"id":7,"layer":1,"geometry":{"type":"point","position":[6,45,0]}}]}"#;
    let scene = parse_scene(source.as_bytes()).unwrap();
    assert_eq!(scene.objects().count(), 1);
    assert!(parse_scene(source.replace("[6,45,0]", "[6,91,0]").as_bytes()).is_err());
    assert!(
        parse_scene(
            source
                .replace("\"schema_version\":1", "\"schema_version\":2")
                .as_bytes()
        )
        .is_err()
    );
    assert!(parse_scene(br#"{"schema_version":1,"layers":[1],"objects":[{"id":7,"layer":1,"geometry":{"type":"polygon","outer":[[0,0,0]],"holes":[]}}]}"#).is_err());
}
