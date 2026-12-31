//! Persistent batches with stable 64-bit object identities in vertex attributes.
use crate::resources::{Change, UploadProgress, plan};
use mercatia_core::{
    camera::Camera,
    error::{Error, Result},
    geodesy::local_f32,
    lod::ObjectCounts,
    prepared::{BatchId, ObjectBatch, PreparedScene},
    scene::{LayerId, ObjectId},
};
use std::collections::{BTreeMap, BTreeSet};
use wgpu::util::DeviceExt;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    color: [f32; 4],
    id: [u32; 2],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    translation: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    projection: [f32; 4],
    ids: [u32; 4],
    flags: [u32; 4],
}
struct Batch {
    origin: [f64; 3],
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    count: u32,
    bytes: u64,
    vertices: usize,
    objects: Vec<ObjectId>,
}
pub(crate) struct Objects {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    batches: BTreeMap<BatchId, Batch>,
    bytes: u64,
    pending: BTreeSet<BatchId>,
    object_refs: BTreeMap<ObjectId, usize>,
    vertices: usize,
}
impl Objects {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mercatia object layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(112),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mercatia objects"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mercatia objects"),
            source: wgpu::ShaderSource::Wgsl(include_str!("objects.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mercatia objects"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 36,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x4,2=>Uint32x2],
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // Terrain still occludes the draped objects. Keep its depth
                // intact so separately tessellated objects follow layer order.
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 0.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            layout,
            batches: BTreeMap::new(),
            bytes: 0,
            pending: BTreeSet::new(),
            object_refs: BTreeMap::new(),
            vertices: 0,
        }
    }
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub(crate) fn clear(&mut self) {
        self.batches.clear();
        self.pending.clear();
        self.object_refs.clear();
        self.bytes = 0;
        self.vertices = 0;
    }

    pub(crate) fn counts(&self) -> ObjectCounts {
        ObjectCounts {
            objects: self.object_refs.len(),
            vertices: self.vertices,
        }
    }

    pub(crate) fn contains_object(&self, id: ObjectId) -> bool {
        self.object_refs.contains_key(&id)
    }

    pub(crate) fn sync_bounded(
        &mut self,
        device: &wgpu::Device,
        prepared: &PreparedScene,
        changed: &[BatchId],
        budget: u64,
        transfer_limit: u64,
    ) -> Result<UploadProgress> {
        self.pending.extend(changed);
        let changes = self
            .pending
            .iter()
            .map(|id| Change {
                id: *id,
                before: self.batches.get(id).map_or(0, |batch| batch.bytes),
                after: prepared.batch(id).map_or(0, batch_bytes),
            })
            .collect();
        let (selected, bytes) = plan(changes, self.bytes, budget, transfer_limit)?;
        self.sync(device, prepared, &selected, budget)?;
        Ok(UploadProgress {
            bytes,
            pending_batches: self.pending.len(),
        })
    }

    pub fn sync(
        &mut self,
        device: &wgpu::Device,
        prepared: &PreparedScene,
        changed: &[BatchId],
        budget: u64,
    ) -> Result<()> {
        let changed: BTreeSet<_> = changed.iter().copied().collect();
        let mut bytes = self.bytes;
        for id in &changed {
            bytes -= self.batches.get(id).map_or(0, |b| b.bytes);
            if let Some(batch) = prepared.batch(id) {
                let limit = device.limits().max_buffer_size;
                if batch.vertices.is_empty()
                    || batch.indices.is_empty()
                    || batch.vertices.len() as u64 * 36 > limit
                    || batch.indices.len() as u64 * 4 > limit
                    || batch.indices.len() > u32::MAX as usize
                    || batch
                        .indices
                        .iter()
                        .any(|&i| i as usize >= batch.vertices.len())
                    || batch.vertices.iter().any(|v| {
                        !v.position
                            .iter()
                            .chain(v.color.iter())
                            .all(|v| v.is_finite())
                    })
                {
                    return Err(Error::InvalidData("invalid object batch".into()));
                }
                bytes += batch_bytes(batch);
            }
        }
        if bytes > budget {
            return Err(Error::BudgetExceeded);
        }
        for id in &changed {
            self.pending.remove(id);
            if let Some(old) = self.batches.remove(id) {
                self.vertices -= old.vertices;
                for id in old.objects {
                    if let Some(refs) = self.object_refs.get_mut(&id) {
                        *refs -= 1;
                        if *refs == 0 {
                            self.object_refs.remove(&id);
                        }
                    }
                }
            }
        }
        for id in changed {
            let Some(batch) = prepared.batch(&id) else {
                continue;
            };
            let vertices: Vec<_> = batch
                .vertices
                .iter()
                .map(|v| Vertex {
                    position: v.position,
                    color: v.color,
                    id: [v.object.0 as u32, (v.object.0 >> 32) as u32],
                })
                .collect();
            let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("object vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("object indices"),
                contents: bytemuck::cast_slice(&batch.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("object camera"),
                size: 112,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("object batch"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }],
            });
            self.vertices += vertices.len();
            for id in &batch.object_ids {
                *self.object_refs.entry(*id).or_default() += 1;
            }
            self.batches.insert(
                id,
                Batch {
                    origin: batch.origin.to_array(),
                    vertex,
                    index,
                    uniform,
                    bind,
                    count: batch.indices.len() as u32,
                    bytes: batch_bytes(batch),
                    vertices: vertices.len(),
                    objects: batch.object_ids.clone(),
                },
            );
        }
        self.bytes = bytes;
        Ok(())
    }
    pub fn update_camera(
        &self,
        queue: &wgpu::Queue,
        camera: &Camera,
        selected: Option<ObjectId>,
        hovered: Option<ObjectId>,
        highlights_only: bool,
    ) -> Result<()> {
        let [right, up, forward] = camera.frame();
        let vector = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32, 0.0];
        let selected_id = selected.map_or(0, |id| id.0);
        let hovered_id = hovered.map_or(0, |id| id.0);
        for batch in self.batches.values() {
            let translation = local_f32(batch.origin.into(), camera.eye())?;
            let uniform = Uniforms {
                translation: [translation[0], translation[1], translation[2], 0.0],
                right: vector(right.to_array()),
                up: vector(up.to_array()),
                forward: vector(forward.to_array()),
                projection: [
                    (camera.projection().tangent() * camera.viewport().aspect()) as f32,
                    camera.projection().tangent() as f32,
                    camera.projection().near() as f32,
                    camera.projection().far() as f32,
                ],
                ids: [
                    selected_id as u32,
                    (selected_id >> 32) as u32,
                    hovered_id as u32,
                    (hovered_id >> 32) as u32,
                ],
                flags: [
                    u32::from(selected.is_some()),
                    u32::from(hovered.is_some()),
                    u32::from(highlights_only),
                    0,
                ],
            };
            queue.write_buffer(&batch.uniform, 0, bytemuck::bytes_of(&uniform));
        }
        Ok(())
    }
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        layers: &[LayerId],
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Mercatia draped objects"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        for layer in layers {
            for (id, batch) in &self.batches {
                if id.layer != *layer {
                    continue;
                }
                pass.set_bind_group(0, &batch.bind, &[]);
                pass.set_vertex_buffer(0, batch.vertex.slice(..));
                pass.set_index_buffer(batch.index.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..batch.count, 0, 0..1);
            }
        }
    }
}

fn batch_bytes(batch: &ObjectBatch) -> u64 {
    batch.vertices.len() as u64 * 36 + batch.indices.len() as u64 * 4 + 112
}
