//! Offscreen GPU diagnostic, separate from presentation measurements.
use crate::profiles::{Profile, Scenario};
use mercatia_core::{
    camera::{Camera, Viewport},
    error::{Error, Result},
    geodesy::Geodetic,
    globe::Globe,
    prepared::PreparedScene,
    scene::ObjectId,
};
use mercatia_wgpu::{
    renderer::{OUTPUT_FORMAT, RenderMode, Renderer},
    wgpu,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn objects_ready(prepared: &PreparedScene, expected: &[u64]) -> bool {
    expected.iter().all(|&id| {
        prepared
            .batches()
            .any(|batch| batch.object_ids.contains(&ObjectId(id)) && !batch.indices.is_empty())
    })
}

pub fn snapshot(data: &Path, cache: &Path, output: &Path, focus: Option<&str>) -> Result<()> {
    snapshot_mode(data, cache, output, focus, RenderMode::S5)
}

pub fn snapshot_mode(
    data: &Path,
    cache: &Path,
    output: &Path,
    focus: Option<&str>,
    mode: RenderMode,
) -> Result<()> {
    capture(data, cache, output, View::Control(focus), mode)
}

/// Render a fixed pose from one of the recorded recipes, outside timed passes.
pub fn snapshot_profile(
    data: &Path,
    cache: &Path,
    output: &Path,
    scenario: Scenario,
    at_ms: u32,
    mode: RenderMode,
) -> Result<()> {
    if at_ms > 60_000 {
        return Err(Error::InvalidData(
            "profile snapshot time must be within 0..=60000 ms".into(),
        ));
    }
    capture(data, cache, output, View::Recipe(scenario, at_ms), mode)
}

/// Capture the analytic thin-raster or ridge control defined by replay.json.
pub fn snapshot_reference(
    data: &Path,
    cache: &Path,
    output: &Path,
    mode: RenderMode,
) -> Result<()> {
    let path = data.join("replay.json");
    let file = std::fs::File::open(&path).map_err(|source| Error::Io { path, source })?;
    let control = serde_json::from_reader(file).map_err(|e| Error::InvalidData(e.to_string()))?;
    capture(data, cache, output, View::Reference(control), mode)
}

#[derive(serde::Deserialize)]
struct ControlReference {
    orbit: [f64; 5],
    viewport: [u32; 2],
    #[serde(default)]
    markers: Vec<ReferenceMarker>,
}

#[derive(serde::Deserialize)]
struct ReferenceMarker {
    pixel: [f64; 2],
    id: Option<u64>,
    ecef_m: Option<[f64; 3]>,
}

enum View<'a> {
    Control(Option<&'a str>),
    Recipe(Scenario, u32),
    Reference(ControlReference),
}

fn capture(
    data: &Path,
    cache: &Path,
    output: &Path,
    view: View<'_>,
    mode: RenderMode,
) -> Result<()> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| Error::InvalidData(e.to_string()))?;
    println!("Adapter: {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .map_err(|e| Error::InvalidData(e.to_string()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    assert!(Renderer::new(&device, &queue, [0, 100], OUTPUT_FORMAT, 100_000).is_err());
    assert!(
        Renderer::new(
            &device,
            &queue,
            [100, 100],
            wgpu::TextureFormat::Bgra8Unorm,
            100_000
        )
        .is_err()
    );
    let size = match &view {
        View::Control(_) => [1280, 720],
        View::Recipe(..) => crate::profiles::VIEWPORT,
        View::Reference(control) => control.viewport,
    };
    let viewport = Viewport::new(size[0], size[1])?;
    let mut globe = Globe::open(data, cache, viewport)?;
    let require_settled = !matches!(&view, View::Control(_));
    let diagnostic = matches!(&view, View::Recipe(..));
    let mut reference_markers = Vec::new();
    let expected: &[u64] = match view {
        View::Control(Some("region")) => {
            globe.focus(6.0, 45.0, 30_000.0)?;
            &[1, 2, 3, 4, 5]
        }
        View::Control(Some("dateline")) => {
            globe.focus(180.0, 10.0, 80_000.0)?;
            &[6, 7]
        }
        View::Control(Some("pole")) => {
            globe.focus(0.0, 89.9, 500_000.0)?;
            &[8]
        }
        View::Control(None) => &[],
        View::Control(Some(_)) => return Err(Error::InvalidData("unknown focus".into())),
        View::Recipe(scenario, at_ms) => {
            let profile = Profile::new(scenario, 1);
            globe.scene = profile.scene()?;
            globe
                .camera
                .reset(&profile.camera_at(at_ms).camera(viewport)?)?;
            globe.configure_object_detail(mercatia_core::lod::LodBudget::new(90_000, 350_000)?);
            // A capture with poor coverage is still evidence. Do not require
            // the expected object to be drawn before saving a recipe view.
            &[]
        }
        View::Reference(control) => {
            let [longitude, latitude, distance, heading, tilt] = control.orbit;
            let camera = Camera::new(
                Geodetic::new(longitude, latitude, 0.0)?,
                distance,
                heading,
                tilt,
                viewport,
                globe.camera.projection(),
            )?;
            globe.camera.reset(&camera)?;
            reference_markers = control.markers;
            &[]
        }
    };
    if let Some(id) = expected
        .iter()
        .find(|&&id| globe.scene.object(ObjectId(id)).is_none())
    {
        return Err(Error::InvalidData(format!("missing control object {id}")));
    }
    let mut renderer = Renderer::new(&device, &queue, size, OUTPUT_FORMAT, 256 * 1024 * 1024)?;
    renderer.configure_render_mode(&mut globe, mode)?;
    let start = Instant::now();
    let mut visible_count = 0;
    let mut complete = false;
    let mut pending_batches = 0;
    while start.elapsed() < Duration::from_secs(60) {
        let (ready, visible) = globe.update()?;
        for tile in ready {
            renderer.upload(tile.key, &tile.mesh, &tile.imagery)?;
        }
        visible_count = visible.len();
        let progress = renderer.render_globe(&mut globe, &visible, 16 * 1024 * 1024)?;
        pending_batches = progress.pending_batches;
        let ready = if matches!(mode, RenderMode::Textures | RenderMode::Hybrid) {
            renderer.object_detail_current(&globe, progress.pending_batches)
                && expected
                    .iter()
                    .all(|&id| renderer.overlay_contributes_object(ObjectId(id)))
        } else {
            progress.pending_batches == 0
                && objects_ready(globe.prepared_scene(), expected)
                && (!require_settled || globe.objects_current())
        };
        if visible_count > 0
            && ready
            && (!expected.is_empty() || start.elapsed() >= Duration::from_secs(8))
        {
            complete = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if !complete && (!diagnostic || visible_count == 0) {
        return Err(Error::InvalidData(format!(
            "snapshot timed out waiting for terrain and prepared control objects {expected:?}"
        )));
    }
    if !complete {
        eprintln!(
            "Recipe detail incomplete after 60 seconds (terrain settled: {}, pending object batches: {pending_batches})",
            globe.stationary_terrain_ready()
        );
    }
    let pixels = mercatia_wgpu::readback::rgba(&renderer)?;
    if visible_count == 0
        || pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[1] > 40)
            .count()
            < 10_000
    {
        return Err(Error::InvalidData(
            "offscreen globe did not produce enough visible terrain".into(),
        ));
    }
    image::save_buffer(output, &pixels, size[0], size[1], image::ColorType::Rgba8)
        .map_err(|e| Error::InvalidData(e.to_string()))?;
    let mut max_horizontal_error = 0.0_f64;
    for marker in &reference_markers {
        let pixel = marker.pixel.map(f64::floor);
        let pick = globe.point(pixel, false)?;
        if pick.object.map(|id| id.0) != marker.id
            || pick.coverage != mercatia_core::pick_result::PickCoverage::Available
        {
            return Err(Error::InvalidData(format!(
                "control pick {pixel:?}: expected {:?}, got {:?}",
                marker.id, pick.object
            )));
        }
        if let Some(expected) = marker.ecef_m {
            let actual = pick
                .position
                .ok_or(Error::MissingCoverage)?
                .to_ecef()
                .to_array();
            max_horizontal_error =
                max_horizontal_error.max((actual[1] - expected[1]).hypot(actual[2] - expected[2]));
        }
    }
    if !reference_markers.is_empty() {
        println!(
            "{} control hits, maximum horizontal pointing error {:.6} m where surveyed",
            reference_markers.len(),
            max_horizontal_error
        );
        if max_horizontal_error > 0.10 {
            return Err(Error::InvalidData(format!(
                "pointing control exceeded 0.10 m: {max_horizontal_error:.6} m"
            )));
        }
    }
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(Error::InvalidData(error.to_string()));
    }
    println!(
        "Visible tiles: {visible_count}; prepared control objects: {expected:?}; tracked GPU bytes: {}; capture: {}",
        renderer.allocated_bytes(),
        output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_without_prepared_objects_cannot_complete_dateline_capture() {
        assert!(!objects_ready(&PreparedScene::default(), &[6, 7]));
    }
}
