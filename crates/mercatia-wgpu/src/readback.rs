//! Diagnostic readback; not used in the interactive frame loop.
use crate::renderer::Renderer;
use mercatia_core::error::{Error, Result};
/// Reads RGBA8 output after a bounded GPU wait. Does not prove display presentation.
pub fn rgba(renderer: &Renderer) -> Result<Vec<u8>> {
    let [width, height] = renderer.size();
    let stride = (width * 4).div_ceil(256) * 256;
    let device = renderer.device();
    let queue = renderer.queue();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Mercatia capture"),
        size: u64::from(stride) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: renderer.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .map_err(|e| Error::InvalidData(format!("capture GPU wait: {e}")))?;
    rx.recv_timeout(std::time::Duration::from_secs(1))
        .map_err(|e| Error::InvalidData(e.to_string()))?
        .map_err(|e| Error::InvalidData(e.to_string()))?;
    let mapped = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|e| Error::InvalidData(e.to_string()))?;
    let mut output = Vec::with_capacity(width as usize * height as usize * 4);
    for row in mapped.chunks_exact(stride as usize) {
        output.extend(&row[..width as usize * 4]);
    }
    drop(mapped);
    buffer.unmap();
    Ok(output)
}
