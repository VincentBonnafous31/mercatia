use mercatia_core::{
    terrain::TerrainMesh,
    tiles::{Coverage, Kind, Tile, TileData, TileKey},
};
fn tile(x: u32) -> Tile {
    let key = TileKey::new("reference", "1", Kind::Height, 1, x, 0).unwrap();
    let bounds = key.bounds().unwrap();
    let [w, s, e, n] = bounds;
    let values = vec![
        (w + n) as f32,
        (e + n) as f32,
        (w + s) as f32,
        (e + s) as f32,
    ];
    Tile {
        key,
        bounds,
        width: 2,
        height: 2,
        data: TileData::Height(values),
        coverage: Coverage::Exact,
        warnings: vec![],
    }
}
#[test]
fn shared_edges_are_identical_before_local_conversion() {
    let a = TerrainMesh::build(&tile(1), 0.0).unwrap();
    let b = TerrainMesh::build(&tile(2), 0.0).unwrap();
    assert!((a.positions[1] - b.positions[0]).length() < 1e-8);
    assert!((a.positions[3] - b.positions[2]).length() < 1e-8);
    assert_eq!(a.indices.len(), 6);
}
#[test]
fn bilinear_surface_and_missing_cells_are_explicit() {
    let mut t = tile(2);
    assert_eq!(t.sample(45.0, 45.0).unwrap(), 90.0);
    if let TileData::Height(values) = &mut t.data {
        values[0] = f32::NAN;
    }
    let mesh = TerrainMesh::build(&t, 50.0).unwrap();
    assert_eq!(mesh.surface_indices, 0);
    assert_eq!(mesh.missing_cells, 1);
    assert!(mesh.indices.is_empty());
}
#[test]
fn skirts_are_below_surface_and_invalid_grid_is_rejected() {
    let mesh = TerrainMesh::build(&tile(2), 100.0).unwrap();
    assert_eq!(mesh.surface_indices, 6);
    assert!(mesh.indices.len() > 6);
    let mut t = tile(2);
    t.width = 0;
    assert!(TerrainMesh::build(&t, 100.0).is_err());
}

#[test]
fn skirt_depth_covers_coarse_ellipsoid_chord_error() {
    let mut t = tile(2);
    t.width = 33;
    t.height = 33;
    t.data = TileData::Height(vec![0.0; 1089]);
    let depth = TerrainMesh::recommended_skirt(&t).unwrap();
    // Independent bound: 90/32 degrees per edge gives about 1921 m sag.
    assert!(depth > 1900.0);
    assert!(TerrainMesh::build(&t, depth).is_ok());
}
