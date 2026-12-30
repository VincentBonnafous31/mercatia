use mercatia_egui::coordinates::physical_pointer;
#[test]
fn viewport_offset_scale_and_invalid_input() {
    assert_eq!(
        physical_pointer([120.0, 80.0], [100.0, 50.0], 2.0).unwrap(),
        [40.0, 60.0]
    );
    assert!(physical_pointer([0.0, 0.0], [0.0, 0.0], 0.0).is_err());
    assert!(physical_pointer([f32::NAN, 0.0], [0.0, 0.0], 1.0).is_err());
    assert!(physical_pointer([f32::MAX, 0.0], [-f32::MAX, 0.0], 2.0).is_err());
}
