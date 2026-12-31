use mercatia_wgpu::renderer::RenderMode;
use std::path::PathBuf;

#[test]
#[ignore = "requires a GPU for a depth and layer priority regression"]
fn foreground_layer_is_opaque_over_the_base_polygon() {
    check_overlap(RenderMode::S5);
}

#[test]
#[ignore = "requires a GPU for draped texture composition"]
fn texture_and_hybrid_layers_cover_the_base_polygon() {
    for mode in [RenderMode::Textures, RenderMode::Hybrid] {
        check_overlap(mode);
    }
}

fn check_overlap(mode: RenderMode) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("overlap-regression-{}", mode.name()));
    let data = root.join("data");
    if !data.exists() {
        mercatia_demo::generate::generate(&data, 1).unwrap();
    }
    std::fs::write(
        data.join("control-scene.json"),
        include_bytes!("../../../fixtures/s5/overlap.json"),
    )
    .unwrap();
    let cache = std::env::var_os("MERCATIA_SNAPSHOT_CACHE")
        .map_or_else(|| root.join("cache"), PathBuf::from);
    let output = root.join("capture.png");
    mercatia_demo::snapshot::snapshot_mode(&data, &cache, &output, Some("dateline"), mode).unwrap();
    let pixels = image::open(output).unwrap().to_rgba8();

    // Sample interiors, several pixels away from the polygons' shared edges.
    for (id, xs, expected) in [
        (6, 530..595, [255_u8, 204, 51, 255]),
        (7, 615..675, [51, 230, 128, 255]),
        (8, 690..732, [242, 128, 51, 255]),
    ] {
        let misses = (345..375)
            .flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| {
                pixels
                    .get_pixel(x, y)
                    .0
                    .into_iter()
                    .zip(expected)
                    .any(|(actual, wanted)| actual.abs_diff(wanted) > 1)
            })
            .count();
        println!("polygon {id}: {misses} interior pixels with the wrong colour");
        assert_eq!(misses, 0, "polygon {id} is not opaque");
    }
}
