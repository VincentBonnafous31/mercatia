//! Offscreen GPU diagnostic, separate from presentation measurements.
use mercatia_core::{
    camera::Viewport,
    error::{Error, Result},
    globe::Globe,
    prepared::PreparedScene,
    scene::ObjectId,
};
use mercatia_wgpu::{
    renderer::{OUTPUT_FORMAT, Renderer},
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
    let mut globe = Globe::open(data, cache, Viewport::new(1280, 720)?)?;
    let expected: &[u64] = match focus {
        Some("region") => {
            globe.focus(6.0, 45.0, 30_000.0)?;
            &[1, 2, 3, 4, 5]
        }
        Some("dateline") => {
            globe.focus(180.0, 10.0, 80_000.0)?;
            &[6, 7]
        }
        Some("pole") => {
            globe.focus(0.0, 89.9, 500_000.0)?;
            &[8]
        }
        None => &[],
        Some(_) => return Err(Error::InvalidData("unknown focus".into())),
    };
    if let Some(id) = expected
        .iter()
        .find(|&&id| globe.scene.object(ObjectId(id)).is_none())
    {
        return Err(Error::InvalidData(format!("missing control object {id}")));
    }
    let mut renderer = Renderer::new(
        &device,
        &queue,
        [1280, 720],
        OUTPUT_FORMAT,
        256 * 1024 * 1024,
    )?;
    let start = Instant::now();
    let mut visible_count = 0;
    let mut complete = false;
    while start.elapsed() < Duration::from_secs(60) {
        let (ready, visible) = globe.update()?;
        for tile in ready {
            renderer.upload(tile.key, &tile.mesh, &tile.imagery)?;
        }
        visible_count = visible.len();
        match globe.prepare_objects() {
            Ok(changed) => renderer.sync_objects(globe.prepared_scene(), &changed)?,
            Err(Error::MissingCoverage) => {}
            Err(error) => return Err(error),
        }
        renderer.render(&globe.camera, &visible)?;
        renderer.render_objects(&globe.camera, &globe.scene)?;
        if visible_count > 0
            && objects_ready(globe.prepared_scene(), expected)
            && (!expected.is_empty() || start.elapsed() >= Duration::from_secs(8))
        {
            complete = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if !complete {
        return Err(Error::InvalidData(format!(
            "snapshot timed out waiting for terrain and prepared control objects {expected:?}"
        )));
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
    image::save_buffer(output, &pixels, 1280, 720, image::ColorType::Rgba8)
        .map_err(|e| Error::InvalidData(e.to_string()))?;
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
