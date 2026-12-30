//! Persistent offscreen terrain rendering using the host device and queue.
use mercatia_core::{
    camera::Camera,
    error::{Error, Result},
    geodesy::local_f32,
    terrain::TerrainMesh,
    tiles::{Tile, TileData, TileKey},
};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

pub const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    translation: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    projection: [f32; 4],
}
struct GpuTile {
    origin: [f64; 3],
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    count: u32,
    bytes: u64,
}
pub struct Renderer {
    objects: crate::objects::Objects,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    size: [u32; 2],
    tiles: HashMap<TileKey, GpuTile>,
    budget: u64,
    allocated: u64,
}
impl Renderer {
    /// Synchronizes changed object batches within a per-frame buffer upload limit.
    /// Poll on later frames to apply changes still pending.
    pub fn sync_objects_bounded(
        &mut self,
        prepared: &mercatia_core::prepared::PreparedScene,
        changed: &[mercatia_core::prepared::BatchId],
        transfer_limit_bytes: u64,
    ) -> Result<crate::resources::UploadProgress> {
        self.objects.sync_bounded(
            &self.device,
            prepared,
            changed,
            self.budget.saturating_sub(self.allocated),
            transfer_limit_bytes,
        )
    }

    /// Counts uploaded source identities and render vertices before rasterization.
    pub fn object_counts(&self) -> mercatia_core::lod::ObjectCounts {
        self.objects.counts()
    }

    /// Reports whether a source identity is in the uploaded draw batches.
    pub fn contains_object(&self, id: mercatia_core::scene::ObjectId) -> bool {
        self.objects.contains_object(id)
    }

    /// Device and queue must be the pair returned by the host's request_device.
    /// Only RGBA8 output is supported by this S5 texture integration.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: [u32; 2],
        format: wgpu::TextureFormat,
        budget: u64,
    ) -> Result<Self> {
        Self::validate_size(device, size)?;
        if format != OUTPUT_FORMAT {
            return Err(Error::InvalidData("unsupported output format".into()));
        }
        let targets = u64::from(size[0]) * u64::from(size[1]) * 8;
        if targets > budget {
            return Err(Error::BudgetExceeded);
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mercatia terrain layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(80),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mercatia terrain pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mercatia terrain"),
            source: wgpu::ShaderSource::Wgsl(include_str!("terrain.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mercatia terrain"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 20,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x2],
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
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
        let (color, color_view, depth, depth_view) = Self::targets(device, size);
        Ok(Self {
            objects: crate::objects::Objects::new(device, format),
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            layout,
            color,
            color_view,
            depth,
            depth_view,
            size,
            tiles: HashMap::new(),
            budget,
            allocated: targets,
        })
    }
    fn validate_size(device: &wgpu::Device, size: [u32; 2]) -> Result<()> {
        if size.contains(&0)
            || size
                .iter()
                .any(|&v| v > device.limits().max_texture_dimension_2d)
        {
            return Err(Error::InvalidData(
                "invalid render target dimensions".into(),
            ));
        }
        Ok(())
    }
    fn targets(
        device: &wgpu::Device,
        size: [u32; 2],
    ) -> (
        wgpu::Texture,
        wgpu::TextureView,
        wgpu::Texture,
        wgpu::TextureView,
    ) {
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mercatia output"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mercatia depth"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        (color, color_view, depth, depth_view)
    }
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
    pub fn output(&self) -> &wgpu::TextureView {
        &self.color_view
    }
    pub fn texture(&self) -> &wgpu::Texture {
        &self.color
    }
    pub fn size(&self) -> [u32; 2] {
        self.size
    }
    pub fn allocated_bytes(&self) -> u64 {
        self.allocated + self.objects.bytes()
    }
    pub fn contains(&self, key: &TileKey) -> bool {
        self.tiles.contains_key(key)
    }
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) -> Result<bool> {
        if device != &self.device {
            return Err(Error::InvalidData("renderer device mismatch".into()));
        }
        Self::validate_size(device, size)?;
        if size == self.size {
            return Ok(false);
        }
        let allocation = self.allocated - u64::from(self.size[0]) * u64::from(self.size[1]) * 8
            + u64::from(size[0]) * u64::from(size[1]) * 8;
        if allocation + self.objects.bytes() > self.budget {
            return Err(Error::BudgetExceeded);
        }
        (self.color, self.color_view, self.depth, self.depth_view) = Self::targets(device, size);
        self.size = size;
        self.allocated = allocation;
        Ok(true)
    }
    pub fn remove(&mut self, key: &TileKey) {
        if let Some(tile) = self.tiles.remove(key) {
            self.allocated -= tile.bytes;
        }
    }
    /// Uploads only new or changed tile resources. Source mesh remains CPU-owned.
    pub fn upload(&mut self, key: TileKey, mesh: &TerrainMesh, image: &Tile) -> Result<()> {
        key.validate()?;
        let TileData::Imagery(pixels) = &image.data else {
            return Err(Error::InvalidData("terrain material needs imagery".into()));
        };
        if image.width == 0
            || image.height == 0
            || image.width > self.device.limits().max_texture_dimension_2d
            || image.height > self.device.limits().max_texture_dimension_2d
            || pixels.len() != image.width as usize * image.height as usize * 4
            || mesh.vertices.is_empty()
            || mesh.indices.len() > u32::MAX as usize
            || mesh
                .indices
                .iter()
                .any(|&v| v as usize >= mesh.vertices.len())
        {
            return Err(Error::InvalidData("invalid terrain upload".into()));
        }
        let bytes = (mesh.vertices.len() * 20 + mesh.indices.len() * 4 + pixels.len() + 80) as u64;
        let old = self.tiles.get(&key).map_or(0, |t| t.bytes);
        if self.allocated - old + bytes + self.objects.bytes() > self.budget {
            return Err(Error::BudgetExceeded);
        }
        let [w, s, e, n] = key.bounds()?;
        let [iw, is, ie, ine] = image.bounds;
        if iw > w || is > s || ie < e || ine < n {
            return Err(Error::InvalidData("imagery does not cover terrain".into()));
        }
        let vertices: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| {
                [
                    v[0],
                    v[1],
                    v[2],
                    ((w + (e - w) * f64::from(v[3]) - iw) / (ie - iw)) as f32,
                    ((ine - (n - (n - s) * f64::from(v[4]))) / (ine - is)) as f32,
                ]
            })
            .collect();
        let vertex = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("terrain vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("terrain indices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain camera"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("local imagery"),
            size: wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            texture.size(),
        );
        let view = texture.create_view(&Default::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain tile"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        self.allocated = self.allocated - old + bytes;
        self.tiles.insert(
            key,
            GpuTile {
                origin: mesh.origin.to_array(),
                vertex,
                index,
                uniform,
                bind,
                count: mesh.indices.len() as u32,
                bytes,
            },
        );
        Ok(())
    }
    /// Records and submits a frame. This timestamp is not a displayed-frame measurement.
    pub fn render(&self, camera: &Camera, visible: &[TileKey]) -> Result<()> {
        if camera.viewport().size() != self.size {
            return Err(Error::InvalidData("camera/target size mismatch".into()));
        }
        let [right, up, forward] = camera.frame();
        let vec4 = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32, 0.0];
        for key in visible {
            if let Some(tile) = self.tiles.get(key) {
                let translation = local_f32(tile.origin.into(), camera.eye())?;
                let uniform = Uniforms {
                    translation: [translation[0], translation[1], translation[2], 0.0],
                    right: vec4(right.to_array()),
                    up: vec4(up.to_array()),
                    forward: vec4(forward.to_array()),
                    projection: [
                        (camera.projection().tangent() * camera.viewport().aspect()) as f32,
                        camera.projection().tangent() as f32,
                        camera.projection().near() as f32,
                        camera.projection().far() as f32,
                    ],
                };
                self.queue
                    .write_buffer(&tile.uniform, 0, bytemuck::bytes_of(&uniform));
            }
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Mercatia globe"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.012,
                            g: 0.02,
                            b: 0.04,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            for key in visible {
                if let Some(tile) = self.tiles.get(key) {
                    pass.set_bind_group(0, &tile.bind, &[]);
                    pass.set_vertex_buffer(0, tile.vertex.slice(..));
                    pass.set_index_buffer(tile.index.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..tile.count, 0, 0..1);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
        Ok(())
    }
}

impl Renderer {
    pub fn sync_objects(
        &mut self,
        prepared: &mercatia_core::prepared::PreparedScene,
        changed: &[mercatia_core::prepared::BatchId],
    ) -> Result<()> {
        self.objects.sync(
            &self.device,
            prepared,
            changed,
            self.budget.saturating_sub(self.allocated),
        )
    }
    pub fn render_objects(
        &self,
        camera: &Camera,
        scene: &mercatia_core::scene::Scene,
    ) -> Result<()> {
        self.objects
            .update_camera(&self.queue, camera, scene.selected(), scene.hovered())?;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.objects.draw(
            &mut encoder,
            &self.color_view,
            &self.depth_view,
            scene.layers(),
        );
        self.queue.submit([encoder.finish()]);
        Ok(())
    }
}
