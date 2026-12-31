//! Bounded raster and composition resources for the geographic overlay.
use crate::renderer::OUTPUT_FORMAT;
use mercatia_core::{
    camera::Camera,
    error::{Error, Result},
    geodesy::Geodetic,
    overlay::{BORDER_TEXELS, INTERIOR_TEXELS, Sector, SectorContent, SectorResult, SectorWorker},
    scene::{ObjectId, Scene},
    tiles::TileKey,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use wgpu::util::DeviceExt;

const MAX_VERTICES: usize = 600_000;
const VERTEX_BYTES: u64 = std::mem::size_of::<RasterVertex>() as u64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RasterVertex {
    uv: [f32; 2],
    color: [f32; 4],
    object: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct OverlayUniforms {
    transform: [f32; 4],
    highlights: [u32; 4],
    region: [f32; 4],
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct OverlayTiming {
    pub(crate) completed: u64,
    pub(crate) discarded: u64,
    pub(crate) worker_ns: u64,
    pub(crate) raster_submissions: u64,
}

struct Texture {
    serial: u64,
    views: Option<[wgpu::TextureView; 2]>,
    objects: Vec<ObjectId>,
    vertices: usize,
    last_used: u64,
    texels: u32,
    line_width_m: Option<f64>,
}

impl Texture {
    fn bytes(&self) -> u64 {
        if self.views.is_none() {
            0
        } else {
            u64::from(self.texels + BORDER_TEXELS * 2).pow(2) * 8
        }
    }

    fn resolves(&self, texels: u32, line_width_m: f64) -> bool {
        self.views.is_none()
            || (self.texels >= texels && self.line_width_m.is_none_or(|old| old == line_width_m))
    }
}
struct Draw {
    serial: u64,
    bind: wgpu::BindGroup,
    uniform: wgpu::Buffer,
}
type TileRegion = (TileKey, [f64; 4], Sector);

pub(crate) struct Overlays {
    pub(crate) composite: wgpu::RenderPipeline,
    raster: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    worker: SectorWorker,
    previous: Option<Scene>,
    active: bool,
    serial: u64,
    frame: u64,
    static_tiles: BTreeMap<Sector, Texture>,
    failed: BTreeSet<Sector>,
    changed_while_active: BTreeSet<Sector>,
    active_sector: Option<Sector>,
    worker_line_width_m: f64,
    ready: Option<SectorResult>,
    highlighted: [Option<ObjectId>; 2],
    polar_view: bool,
    draws: HashMap<TileKey, BTreeMap<Sector, Draw>>,
    last_drawn_tiles: Vec<TileRegion>,
    visible_ids: BTreeSet<ObjectId>,
    visible_vertices: usize,
    visible_sectors: usize,
    pub(crate) timing: OverlayTiming,
}

impl Overlays {
    pub(crate) fn new(
        device: &wgpu::Device,
        terrain_layout: &wgpu::BindGroupLayout,
        terrain_shader: &wgpu::ShaderModule,
    ) -> Result<Self> {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mercatia terrain overlay layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let target = [Some(wgpu::ColorTargetState {
            format: OUTPUT_FORMAT,
            blend,
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let composite_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mercatia terrain overlay pipeline layout"),
            bind_group_layouts: &[Some(terrain_layout), Some(&layout)],
            immediate_size: 0,
        });
        let composite = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mercatia terrain overlay composition"),
            layout: Some(&composite_layout),
            vertex: wgpu::VertexState {
                module: terrain_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 20,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x2],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Equal),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: terrain_shader,
                entry_point: Some("fs_overlay"),
                compilation_options: Default::default(),
                targets: &target,
            }),
            multiview_mask: None,
            cache: None,
        });
        let raster_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mercatia geographic rasterization"),
            source: wgpu::ShaderSource::Wgsl(include_str!("overlay_raster.wgsl").into()),
        });
        let raster_targets = [
            target[0].clone(),
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R32Uint,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
        ];
        let raster = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mercatia geographic rasterization"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &raster_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x4,2=>Uint32],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &raster_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &raster_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self {
            composite,
            raster,
            layout,
            sampler,
            worker: SectorWorker::new()?,
            previous: None,
            active: false,
            serial: 0,
            frame: 0,
            static_tiles: BTreeMap::new(),
            failed: BTreeSet::new(),
            changed_while_active: BTreeSet::new(),
            active_sector: None,
            worker_line_width_m: 20.0,
            ready: None,
            highlighted: [None; 2],
            polar_view: false,
            draws: HashMap::new(),
            last_drawn_tiles: Vec::new(),
            visible_ids: BTreeSet::new(),
            visible_vertices: 0,
            visible_sectors: 0,
            timing: OverlayTiming::default(),
        })
    }

    fn invalidate(&mut self, scene: &Scene) -> bool {
        if self.previous.as_ref().is_some_and(|previous| {
            scene.revision() == previous.revision() && scene.same_objects(previous)
        }) {
            return false;
        }
        let Some(old) = self.previous.replace(scene.clone()) else {
            return false;
        };
        let layers_changed = old.layers() != scene.layers();
        let affected: Vec<_> = old
            .objects()
            .filter(|o| {
                scene.object(o.id()).is_none_or(|n| {
                    n.revision() != o.revision() || !std::ptr::eq(n.geometry(), o.geometry())
                })
            })
            .chain(scene.objects().filter(|o| {
                old.object(o.id()).is_none_or(|n| {
                    n.revision() != o.revision() || !std::ptr::eq(n.geometry(), o.geometry())
                })
            }))
            .collect();
        let changed = |sector: Sector, width: f64| {
            layers_changed
                || affected
                    .iter()
                    .any(|o| sector.may_contain_with_width(o, width))
        };
        self.static_tiles
            .retain(|&sector, tile| !changed(sector, tile.line_width_m.unwrap_or(20.0)));
        self.failed.retain(|&sector| !changed(sector, 20.0));
        if let Some(sector) = self
            .active_sector
            .filter(|&sector| changed(sector, self.worker_line_width_m))
        {
            self.changed_while_active.insert(sector);
        }
        if self
            .ready
            .as_ref()
            .is_some_and(|ready| changed(ready.sector, ready.line_width_m))
        {
            self.ready = None;
            self.timing.discarded += 1;
        }
        true
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.static_tiles.values().map(Texture::bytes).sum::<u64>()
            + self.draws.values().map(BTreeMap::len).sum::<usize>() as u64 * 48
    }

    pub(crate) fn counts(&self) -> (usize, usize, usize) {
        (
            self.visible_ids.len(),
            self.visible_vertices,
            self.visible_sectors,
        )
    }

    pub(crate) fn contributes_object(&self, id: ObjectId) -> bool {
        self.visible_ids.contains(&id)
    }

    pub(crate) fn contains_highlight(&self, id: ObjectId) -> bool {
        self.highlighted.contains(&Some(id)) && self.visible_ids.contains(&id)
    }

    pub(crate) fn binds(&self, key: &TileKey) -> impl Iterator<Item = &wgpu::BindGroup> {
        self.draws
            .get(key)
            .into_iter()
            .flat_map(|draws| draws.values().map(|draw| &draw.bind))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        camera: &Camera,
        tiles: &[(TileKey, [f64; 4])],
        budget: u64,
        transfer_limit: u64,
    ) -> Result<crate::resources::UploadProgress> {
        self.frame += 1;
        let mut refresh = self.invalidate(scene);
        let previous_serial = self.serial;
        let previous_count = self.static_tiles.len();
        let eye = camera.eye();
        let polar_view = camera.target().latitude().abs() >= 75.0;
        if self.polar_view != polar_view {
            self.polar_view = polar_view;
            refresh = true;
        }
        let metres_per_pixel = 2.0 * camera.distance() * camera.projection().tangent()
            / f64::from(camera.viewport().size()[1]);
        let line_width_m = (2.0 * 2.0_f64.powf(metres_per_pixel.log2().floor())).max(20.0);
        let mut regions = Vec::new();
        for (key, image) in tiles {
            let area = Sector::terrain(key)?;
            if area.may_be_visible(camera) {
                regions.extend(
                    area.detail_regions(camera, 64)
                        .into_iter()
                        .map(|sector| (key.clone(), *image, sector)),
                );
            }
        }
        let mut wanted: Vec<_> = regions.iter().map(|(_, _, sector)| *sector).collect();
        let oblique_close =
            camera.distance() < 5_000.0 && -camera.frame()[2].dot(camera.target().basis()[2]) < 0.8;
        wanted.sort_by_cached_key(|sector| {
            let [w, s, e, n] = sector.bounds();
            let distance = Geodetic::new((w + e) * 0.5, (n + s) * 0.5, 0.0)
                .map_or(f64::INFINITY, |p| p.to_ecef().distance(eye));
            distance as u64
        });
        wanted.dedup();
        let demanded: BTreeMap<_, _> = wanted
            .iter()
            .map(|&sector| {
                // Oblique views magnify the closest part of a terrain mesh.
                let [west, _, east, _] = sector.bounds();
                let span = east - west;
                let texels = if oblique_close && span < 0.1 {
                    2_048
                } else {
                    INTERIOR_TEXELS
                };
                (sector, texels)
            })
            .collect();
        let ids = [scene.hovered(), scene.selected()];
        if ids != self.highlighted {
            self.highlighted = ids;
            refresh = true;
        }
        if let Some(result) = self.worker.poll()? {
            self.active = false;
            self.active_sector = None;
            self.timing.completed += 1;
            self.timing.worker_ns = self
                .timing
                .worker_ns
                .saturating_add(u64::try_from(result.elapsed.as_nanos()).unwrap_or(u64::MAX));
            if self.changed_while_active.remove(&result.sector) {
                self.timing.discarded += 1;
            } else {
                self.ready = Some(result);
            }
        }
        let mut work = Vec::new();
        let mut considered = BTreeSet::new();
        for &sector in &wanted {
            let mut cursor = Some(sector);
            while let Some(key) = cursor {
                if self.static_tiles.get(&key).is_some_and(|texture| {
                    texture.resolves(
                        demanded.get(&key).copied().unwrap_or(INTERIOR_TEXELS),
                        line_width_m,
                    )
                }) {
                    break;
                }
                if considered.insert(key) && !self.failed.contains(&key) {
                    work.push(key);
                }
                cursor = key.parent();
            }
        }
        // Prepare broad terrain coverage before fine replacements.
        work.sort_by(|a, b| {
            (b.bounds()[2] - b.bounds()[0]).total_cmp(&(a.bounds()[2] - a.bounds()[0]))
        });
        let mut used = 0;
        if let Some(result) = self.ready.take() {
            match result.content {
                Ok(content) => {
                    let bytes = content.vertices.len() as u64 * VERTEX_BYTES;
                    let texels = demanded
                        .get(&result.sector)
                        .copied()
                        .unwrap_or(INTERIOR_TEXELS);
                    let texture_bytes = u64::from(texels + BORDER_TEXELS * 2).pow(2) * 8;
                    if bytes > transfer_limit || (texture_bytes > budget && bytes != 0) {
                        self.failed.insert(result.sector);
                    } else {
                        let tile =
                            self.rasterize(device, queue, content, texels, result.line_width_m);
                        self.static_tiles.insert(result.sector, tile);
                        used = bytes;
                    }
                }
                Err(Error::BudgetExceeded) => {
                    self.failed.insert(result.sector);
                }
                Err(error) => return Err(error),
            }
        }
        if !self.active
            && let Some(&next) = work.iter().find(|sector| {
                !self.static_tiles.get(sector).is_some_and(|texture| {
                    texture.resolves(
                        demanded.get(sector).copied().unwrap_or(INTERIOR_TEXELS),
                        line_width_m,
                    )
                }) && !self.failed.contains(sector)
            })
        {
            let vertices = usize::try_from(transfer_limit / VERTEX_BYTES).unwrap_or(usize::MAX);
            self.worker
                .request(next, scene, MAX_VERTICES.min(vertices), line_width_m)?;
            self.active = true;
            self.active_sector = Some(next);
            self.worker_line_width_m = line_width_m;
        }
        for &key in &wanted {
            let mut cursor = Some(key);
            while let Some(sector) = cursor {
                if let Some(tile) = self.static_tiles.get_mut(&sector) {
                    tile.last_used = self.frame;
                    break;
                }
                cursor = sector.parent();
            }
        }
        while self.bytes() > budget
            || self
                .static_tiles
                .values()
                .filter(|tile| tile.views.is_some())
                .count()
                > 160
        {
            if let Some((&key, _)) = self
                .static_tiles
                .iter()
                .filter(|(_, tile)| tile.views.is_some())
                .min_by_key(|(key, tile)| {
                    (tile.last_used, key.bounds()[2] - key.bounds()[0] > 45.0)
                })
            {
                self.static_tiles.remove(&key);
            } else {
                break;
            }
        }
        while self.static_tiles.len() > 2_048 {
            if let Some((&key, _)) = self
                .static_tiles
                .iter()
                .min_by_key(|(_, tile)| tile.last_used)
            {
                self.static_tiles.remove(&key);
            }
        }
        if refresh
            || previous_serial != self.serial
            || previous_count != self.static_tiles.len()
            || self.last_drawn_tiles != regions
        {
            self.refresh_draws(device, queue, &regions);
            self.last_drawn_tiles = regions;
        }
        let pending = demanded
            .iter()
            .filter(|(sector, texels)| {
                self.static_tiles
                    .get(sector)
                    .is_none_or(|tile| !tile.resolves(**texels, line_width_m))
            })
            .count();
        Ok(crate::resources::UploadProgress {
            bytes: used,
            pending_batches: pending,
        })
    }

    fn rasterize(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        content: SectorContent,
        texels: u32,
        line_width_m: f64,
    ) -> Texture {
        self.serial += 1;
        let count = content.vertices.len();
        let size = texels + BORDER_TEXELS * 2;
        let objects: Vec<_> = content.objects.into_iter().collect();
        let views = if count == 0 {
            None
        } else {
            let vertices: Vec<_> = content
                .vertices
                .into_iter()
                .map(|vertex| RasterVertex {
                    uv: vertex
                        .uv
                        .map(|v| (v * texels as f32 + BORDER_TEXELS as f32) / size as f32),
                    color: vertex.color,
                    object: local_id(&objects, Some(vertex.object)),
                })
                .collect();
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Mercatia sector vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let views = [OUTPUT_FORMAT, wgpu::TextureFormat::R32Uint].map(|format| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("Mercatia vector texture"),
                        size: wgpu::Extent3d {
                            width: size,
                            height: size,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let attachments = views.each_ref().map(|view| {
                    Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Rasterize geographic objects"),
                    color_attachments: &attachments,
                    ..Default::default()
                });
                pass.set_pipeline(&self.raster);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..count as u32, 0..1);
            }
            queue.submit([encoder.finish()]);
            self.timing.raster_submissions += 1;
            Some(views)
        };
        Texture {
            serial: self.serial,
            views,
            objects,
            vertices: count,
            last_used: self.frame,
            texels,
            line_width_m: content.has_lines.then_some(line_width_m),
        }
    }

    fn refresh_draws(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        regions: &[TileRegion],
    ) {
        let mut old_draws = std::mem::take(&mut self.draws);
        self.visible_ids.clear();
        self.visible_vertices = 0;
        self.visible_sectors = 0;
        let mut counted = BTreeSet::new();
        for (key, image, target) in regions {
            let Some((source, tile)) = covering(&self.static_tiles, *target) else {
                continue;
            };
            let Some([color, ids]) = &tile.views else {
                continue;
            };
            if counted.insert(tile.serial) {
                self.visible_ids.extend(&tile.objects);
                self.visible_vertices += tile.vertices;
                self.visible_sectors += 1;
            }
            let [hover, selected] = self.highlighted.map(|id| local_id(&tile.objects, id));
            let highlights = [hover, selected, u32::from(self.polar_view), 0];
            let draws = self.draws.entry(key.clone()).or_default();
            if let Some(draw) = old_draws
                .get_mut(key)
                .and_then(|map| map.remove(target))
                .filter(|draw| draw.serial == tile.serial)
            {
                queue.write_buffer(&draw.uniform, 16, bytemuck::bytes_of(&highlights));
                draws.insert(*target, draw);
                continue;
            }
            let [w, s, e, n] = source.bounds();
            let [iw, is, ie, inorth] = *image;
            let [tw, ts, te, tn] = target.bounds();
            let region = [
                (tw - iw) / (ie - iw),
                (inorth - tn) / (inorth - is),
                (te - iw) / (ie - iw),
                (inorth - ts) / (inorth - is),
            ]
            .map(|v| v as f32);
            let size = tile.texels + BORDER_TEXELS * 2;
            let factor = f64::from(tile.texels) / f64::from(size);
            let pad = f64::from(BORDER_TEXELS) / f64::from(size);
            let transform = [
                pad + factor * (iw - w) / (e - w),
                pad + factor * (n - inorth) / (n - s),
                factor * (ie - iw) / (e - w),
                factor * (inorth - is) / (n - s),
            ]
            .map(|v| v as f32);
            let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Mercatia overlay geographic transform and interaction"),
                contents: bytemuck::bytes_of(&OverlayUniforms {
                    transform,
                    highlights,
                    region,
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Mercatia overlay material"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(color),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(ids),
                    },
                ],
            });
            draws.insert(
                *target,
                Draw {
                    serial: tile.serial,
                    bind,
                    uniform,
                },
            );
        }
    }
}

fn local_id(objects: &[ObjectId], id: Option<ObjectId>) -> u32 {
    id.and_then(|id| objects.binary_search(&id).ok())
        .and_then(|index| u32::try_from(index + 1).ok())
        .unwrap_or(0)
}

fn covering<T>(cache: &BTreeMap<Sector, T>, mut sector: Sector) -> Option<(Sector, &T)> {
    loop {
        if let Some(tile) = cache.get(&sector) {
            return Some((sector, tile));
        }
        sector = sector.parent()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_empty_quadrant_suppresses_its_parent_without_affecting_siblings() {
        let parent = Sector::new(0, 0, 0).unwrap();
        let child = Sector::new(1, 1, 1).unwrap();
        let neighbour = Sector::new(1, 0, 1).unwrap();
        let mut cache = BTreeMap::from([(parent, Some(12))]);
        assert_eq!(covering(&cache, child), Some((parent, &Some(12))));
        cache.insert(child, None);
        assert_eq!(covering(&cache, child), Some((child, &None)));
        assert_eq!(covering(&cache, neighbour), Some((parent, &Some(12))));
        cache.remove(&child);
        assert_eq!(covering(&cache, child), Some((parent, &Some(12))));
    }
}
