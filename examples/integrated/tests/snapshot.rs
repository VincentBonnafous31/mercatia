use mercatia_core::{camera::Viewport, globe::Globe, pick_result::PickCoverage, scene::ObjectId};
use mercatia_wgpu::renderer::RenderMode;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn verify_dateline_picks(data: &Path, cache: &Path) {
    let mut globe = Globe::open(data, cache, Viewport::new(1280, 720).unwrap()).unwrap();
    globe.focus(180.0, 10.0, 80_000.0).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        globe.update().unwrap();
        globe.prepare_objects().unwrap();
        if globe
            .prepared_scene()
            .batches()
            .any(|batch| batch.object_ids.contains(&ObjectId(7)))
        {
            break;
        }
        assert!(Instant::now() < deadline, "dateline terrain did not settle");
        std::thread::sleep(Duration::from_millis(5));
    }
    for (pixel, click, id, selection) in [
        ([560.0, 360.0], true, Some(6), Some(6)),
        ([720.0, 360.0], false, Some(6), Some(6)),
        ([540.0, 264.0], false, Some(7), Some(6)),
        ([640.0, 360.0], true, None, None),
    ] {
        let result = globe.point(pixel, click).unwrap();
        println!(
            "dateline pick {pixel:?}: object {:?}, selection {:?}",
            result.object,
            globe.scene.selected()
        );
        assert_eq!(result.coverage, PickCoverage::Available);
        assert_eq!(result.object, id.map(ObjectId));
        assert_eq!(globe.scene.selected(), selection.map(ObjectId));
    }
}

#[test]
#[ignore = "requires a GPU; generates local S5 data and reads back the control captures"]
fn control_captures_contain_the_expected_objects_and_preserve_the_dateline_hole() {
    check_controls(RenderMode::S5);
}

#[test]
#[ignore = "requires a GPU for the comparison of regional, dateline and polar views"]
fn experimental_controls_are_visible_at_the_dateline_and_pole() {
    for mode in [
        RenderMode::Geometry,
        RenderMode::Textures,
        RenderMode::Hybrid,
    ] {
        check_controls(mode);
    }
}

fn check_controls(mode: RenderMode) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(if mode == RenderMode::S5 {
            "dateline-regression".into()
        } else {
            format!("dateline-regression-{}", mode.name())
        });
    std::fs::create_dir_all(&root).unwrap();
    let data = root.join("data");
    if !data.exists() {
        mercatia_demo::generate::generate(&data, 1).unwrap();
    }
    let output = root.join("capture.png");
    let cache = std::env::var_os("MERCATIA_SNAPSHOT_CACHE")
        .map_or_else(|| root.join("cache"), PathBuf::from);
    mercatia_demo::snapshot::snapshot_mode(&data, &cache, &output, Some("dateline"), mode).unwrap();
    let pixels = image::open(output).unwrap().to_rgba8();
    let yellow = |p: &image::Rgba<u8>| p[0] > 250 && (200..=210).contains(&p[1]) && p[2] < 60;
    let green = |p: &image::Rgba<u8>| p[0] < 60 && p[1] > 220 && (120..=135).contains(&p[2]);
    for (left, right) in [(400, 640), (640, 880)] {
        let count = |predicate: &dyn Fn(&image::Rgba<u8>) -> bool, top, bottom| {
            (left..right)
                .flat_map(|x| (top..bottom).map(move |y| (x, y)))
                .filter(|&(x, y)| predicate(pixels.get_pixel(x, y)))
                .count()
        };
        let polygon = count(&yellow, 290, 430);
        let line = count(&green, 250, 280);
        println!("Columns {left}..{right}: polygon pixels={polygon}, line pixels={line}");
        assert!(polygon > 5_000, "missing polygon half");
        assert!(line > 100, "missing line half");
    }
    for x in 620..660 {
        for y in 345..375 {
            assert!(!yellow(pixels.get_pixel(x, y)), "filled polygon hole");
        }
    }
    let orange = |p: &image::Rgba<u8>| p[0] > 230 && (125..=130).contains(&p[1]) && p[2] < 60;
    let blue = |p: &image::Rgba<u8>| {
        (62..=66).contains(&p[0]) && (151..=155).contains(&p[1]) && p[2] > 250
    };
    let red = |p: &image::Rgba<u8>| p[0] > 230 && (62..=66).contains(&p[1]) && p[2] < 60;
    for (focus, colors) in [
        (
            "region",
            &[
                &yellow as &dyn Fn(&image::Rgba<u8>) -> bool,
                &green,
                &orange,
                &blue,
                &red,
            ][..],
        ),
        ("pole", &[&orange as &dyn Fn(&image::Rgba<u8>) -> bool][..]),
    ] {
        let output = root.join(format!("capture-{focus}.png"));
        mercatia_demo::snapshot::snapshot_mode(&data, &cache, &output, Some(focus), mode).unwrap();
        let pixels = image::open(output).unwrap().to_rgba8();
        for color in colors {
            let count = pixels.pixels().filter(|p| color(p)).count();
            println!("{focus}: {count} pixels of control color");
            assert!(count > 5, "missing control color in {focus}");
        }
        if focus == "pole" {
            // This rectangle sits several pixels inside the opaque control polygon.
            let gaps: Vec<_> = (510..770)
                .flat_map(|x| (211..472).map(move |y| (x, y)))
                .filter(|&(x, y)| !orange(pixels.get_pixel(x, y)))
                .collect();
            println!(
                "pole: {} interior gaps, first {:?}",
                gaps.len(),
                &gaps[..gaps.len().min(8)]
            );
            assert!(gaps.is_empty(), "terrain showing through the polar polygon");
        }
    }
    verify_dateline_picks(&data, &cache);
}
