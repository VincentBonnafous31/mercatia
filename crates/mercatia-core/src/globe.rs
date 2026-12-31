//! Shared CPU controller for the two S5 presentations.
pub use crate::preparation_worker::PreparationTiming;
use crate::{
    cache::{Budgets, TileCache},
    camera::{Camera, Projection, Viewport},
    error::Result,
    geodesy::Geodetic,
    loader::Loader,
    lod::{DetailSelector, LodBudget},
    preparation_worker::{PreparationWorker, View},
    terrain::TerrainMesh,
    tiles::{Kind, LocalSource, Tile, TileKey},
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};
pub struct ReadyTerrain {
    pub key: TileKey,
    pub mesh: TerrainMesh,
    pub imagery: Arc<Tile>,
}
pub struct Globe {
    terrain_settled: bool,
    pub scene: crate::scene::Scene,
    surface: Arc<crate::draping::TileSurface>,
    surface_revision: u64,
    surface_built: u64,
    prepared: crate::prepared::PreparedScene,
    object_worker: PreparationWorker,
    detail_selector: Option<DetailSelector>,
    navigation_active: bool,
    object_view: Option<View>,
    interaction_scene: Option<crate::scene::Scene>,
    projected_detail: bool,
    local_terrain_refinement: bool,
    index: crate::picking::PickIndex,
    pub camera: Camera,
    initial: Camera,
    source: LocalSource,
    loader: Loader,
    pending: HashSet<TileKey>,
    loaded: HashMap<TileKey, Arc<Tile>>,
    terrain_prepared: HashSet<TileKey>,
    failed: HashSet<TileKey>,
    generation: u64,
    pub diagnostics: Vec<String>,
}
impl Globe {
    pub fn open(data: &Path, cache: &Path, viewport: Viewport) -> Result<Self> {
        let source = LocalSource::open(data)?;
        let tile_cache = TileCache::open(
            cache,
            &[source.root().to_path_buf()],
            Budgets {
                cpu_bytes: 64 * 1024 * 1024,
                disk_bytes: 512 * 1024 * 1024,
            },
        )?;
        let loader = Loader::new(vec![source.clone()], Some(tile_cache), 32)?;
        let camera = Camera::new(
            Geodetic::new(6.0, 30.0, 0.0)?,
            16_000_000.0,
            0.0,
            0.0,
            viewport,
            Projection::new(45.0, 0.1, 100_000_000.0)?,
        )?;
        let scene_path = data.join("control-scene.json");
        let scene = if scene_path.exists() {
            crate::scene_io::read_scene(&scene_path)?
        } else {
            crate::scene::Scene::default()
        };
        let mut index = crate::picking::PickIndex::default();
        index.synchronize(&scene)?;
        Ok(Self {
            terrain_settled: false,
            scene,
            surface: Arc::new(crate::draping::TileSurface::new(vec![])),
            surface_revision: 0,
            surface_built: 0,
            prepared: crate::prepared::PreparedScene::default(),
            object_worker: PreparationWorker::new()?,
            detail_selector: None,
            navigation_active: false,
            object_view: None,
            interaction_scene: None,
            projected_detail: false,
            local_terrain_refinement: false,
            index,
            initial: camera.clone(),
            camera,
            source,
            loader,
            pending: HashSet::new(),
            loaded: HashMap::new(),
            terrain_prepared: HashSet::new(),
            failed: HashSet::new(),
            generation: 0,
            diagnostics: vec![],
        })
    }
    pub fn reset(&mut self) -> Result<()> {
        self.camera.reset(&self.initial)
    }
    fn key(&self, level: u8, x: u32, y: u32, kind: Kind) -> TileKey {
        TileKey {
            source: self.source.manifest().id.clone(),
            version: self.source.manifest().version.clone(),
            kind,
            level,
            x,
            y,
        }
    }
    fn available(&self, key: &TileKey) -> bool {
        self.source
            .manifest()
            .tiles
            .iter()
            .any(|e| e.level == key.level && e.x == key.x && e.y == key.y && e.kind == key.kind)
    }
    fn children(&self, key: &TileKey) -> Vec<TileKey> {
        (0..2)
            .flat_map(|dy| {
                (0..2).map(move |dx| {
                    self.key(key.level + 1, key.x * 2 + dx, key.y * 2 + dy, Kind::Height)
                })
            })
            .collect()
    }
    fn refine(&self, key: &TileKey) -> bool {
        if key.level >= 16 {
            return false;
        }
        let Ok([w, s, e, n]) = key.bounds() else {
            return false;
        };
        let Ok(center) = Geodetic::new((w + e) / 2.0, (s + n) / 2.0, 0.0) else {
            return false;
        };
        let span = (e - w).to_radians() * crate::geodesy::SEMI_MAJOR;
        let distance = (center.to_ecef() - self.camera.eye())
            .length()
            .max(self.camera.distance() * 0.5);
        let pixels = span / distance * f64::from(self.camera.viewport().size()[1])
            / (2.0 * self.camera.projection().tangent());
        pixels > 180.0 && self.children(key).iter().all(|c| self.available(c))
    }
    fn visit(&self, key: TileKey, wanted: &mut Vec<TileKey>, visible: &mut Vec<TileKey>) -> bool {
        wanted.push(key.clone());
        let children = self.children(&key);
        if self.refine(&key) {
            for child in &children {
                wanted.push(child.clone());
            }
            if children.iter().all(|c| self.terrain_prepared.contains(c)) {
                for child in children {
                    self.visit(child, wanted, visible);
                }
                return true;
            }
        }
        if self.terrain_prepared.contains(&key) {
            visible.push(key);
            true
        } else {
            false
        }
    }

    fn precision_tiles(&self) -> Result<Vec<TileKey>> {
        if !self.local_terrain_refinement || self.camera.distance() >= 120.0 {
            return Ok(vec![]);
        }
        let mut footprint = Vec::new();
        for root in 0..2 {
            let root = crate::overlay::Sector::new(0, root, 0)?;
            let regions = root.detail_regions(&self.camera, 64);
            if regions.contains(&root) {
                return Ok(vec![]);
            }
            footprint.extend(regions);
        }
        let max_level = self
            .source
            .manifest()
            .levels
            .iter()
            .copied()
            .max()
            .unwrap_or(0);
        for level in (12..=max_level).rev() {
            let mut keys = std::collections::BTreeSet::new();
            for region in &footprint {
                let (detail, x, y) = region.address();
                if detail < level {
                    break;
                }
                keys.insert((x >> (detail - level), y >> (detail - level)));
            }
            if keys.is_empty() || footprint.iter().any(|region| region.address().0 < level) {
                continue;
            }
            let keys: Vec<_> = keys
                .into_iter()
                .map(|(x, y)| self.key(level, x, y, Kind::Height))
                .collect();
            if keys.iter().all(|key| self.available(key)) {
                return Ok(keys);
            }
        }
        Ok(vec![])
    }
    /// Polls bounded I/O and prepares at most two terrain meshes per frame.
    pub fn update(&mut self) -> Result<(Vec<ReadyTerrain>, Vec<TileKey>)> {
        let moving = self.detail_selector.is_some() && self.navigation_active;
        if self.generation != self.camera.generation() && !moving {
            self.generation = self.camera.generation();
            self.loader.set_generation(self.generation);
            self.pending.clear();
            self.failed.clear();
        }
        while let Some(loaded) = self.loader.poll() {
            self.pending.remove(&loaded.requested);
            match loaded.result {
                Ok(tile) => {
                    if tile.key != loaded.requested {
                        self.failed.insert(loaded.requested.clone());
                        self.diagnostics
                            .push(format!("coarser coverage for {:?}", loaded.requested));
                    }
                    if tile.key.kind == Kind::Height && !self.loaded.contains_key(&tile.key) {
                        self.surface_revision += 1;
                    }
                    self.diagnostics.extend(tile.warnings.iter().cloned());
                    self.loaded.insert(tile.key.clone(), tile);
                }
                Err(error) => {
                    self.failed.insert(loaded.requested);
                    self.diagnostics.push(error.to_string());
                }
            }
        }
        if self.surface_built != self.surface_revision {
            self.surface = Arc::new(crate::draping::TileSurface::new(
                self.loaded
                    .values()
                    .filter(|tile| tile.key.kind == Kind::Height)
                    .cloned()
                    .collect(),
            ));
            self.surface_built = self.surface_revision;
        }
        let mut wanted = Vec::new();
        let mut visible = Vec::new();
        for x in 0..2 {
            self.visit(self.key(0, x, 0, Kind::Height), &mut wanted, &mut visible);
        }
        let precision = self.precision_tiles()?;
        if !precision.is_empty()
            && precision
                .iter()
                .all(|key| self.terrain_prepared.contains(key))
        {
            visible.clone_from(&precision);
            wanted.clone_from(&precision);
        }
        wanted.sort_by_key(|k| (k.level, k.y, k.x));
        wanted.dedup();
        if !precision.is_empty() && precision != wanted {
            wanted.retain(|key| !precision.contains(key));
            wanted.splice(..0, precision.iter().cloned());
        }
        for key in &wanted {
            for kind in [Kind::Height, Kind::Imagery] {
                let key = TileKey {
                    kind,
                    ..key.clone()
                };
                if !self.loaded.contains_key(&key)
                    && !self.pending.contains(&key)
                    && !self.failed.contains(&key)
                    && self.loader.request(key.clone(), self.generation).is_ok()
                {
                    self.pending.insert(key);
                }
            }
        }
        let mut ready = Vec::new();
        for key in wanted {
            if ready.len() >= 2 {
                break;
            }
            if self.terrain_prepared.contains(&key) {
                continue;
            }
            let image_key = TileKey {
                kind: Kind::Imagery,
                ..key.clone()
            };
            if let (Some(height), Some(imagery)) =
                (self.loaded.get(&key), self.loaded.get(&image_key))
            {
                match TerrainMesh::build(height, TerrainMesh::recommended_skirt(height)?) {
                    Ok(mesh) => {
                        ready.push(ReadyTerrain {
                            key: key.clone(),
                            mesh,
                            imagery: imagery.clone(),
                        });
                        self.terrain_prepared.insert(key);
                    }
                    Err(error) => {
                        self.failed.insert(key);
                        self.diagnostics.push(error.to_string());
                    }
                }
            }
        }
        if self.diagnostics.len() > 100 {
            self.diagnostics.drain(..self.diagnostics.len() - 100);
        }
        self.terrain_settled = self.pending.is_empty() && ready.is_empty();
        Ok((ready, visible))
    }
    /// Call if the GPU rejected an upload, so preparation can be retried.
    pub fn reject(&mut self, key: &TileKey) {
        self.terrain_prepared.remove(key);
    }
}

impl Globe {
    /// Enables budgeted object detail for a workload controlled by the host.
    pub fn configure_object_detail(&mut self, budget: LodBudget) {
        self.detail_selector = Some(DetailSelector::new(budget));
        if let Some(selector) = &mut self.detail_selector {
            selector.set_projected(self.projected_detail);
        }
        self.object_view = None;
    }

    /// Opt in to projected-error-based geometric subdivision.
    pub fn set_projected_object_detail(&mut self, enabled: bool) {
        self.projected_detail = enabled;
        if enabled && self.detail_selector.is_none() {
            // The instrumented host configures its own reference budgets.
            if let Ok(budget) = LodBudget::new(350_000, 1_000_000) {
                self.configure_object_detail(budget);
            }
        } else if let Some(selector) = &mut self.detail_selector {
            selector.set_projected(enabled);
        }
    }

    /// Prefer complete local terrain coverage at close range for texture draping.
    /// Until all required local meshes are ready, the regular terrain remains visible.
    pub fn set_local_terrain_refinement(&mut self, enabled: bool) {
        self.local_terrain_refinement = enabled;
    }

    /// Indicates whether the terrain has settled with the camera at rest.
    pub fn stationary_terrain_ready(&self) -> bool {
        self.terrain_settled && !self.navigation_active
    }

    /// Prepare a bounded geometry pass from the hovered and selected objects.
    /// Call instead of preparing the full scene when using the hybrid mode.
    pub fn prepare_interaction_objects(&mut self) -> Result<Vec<crate::prepared::BatchId>> {
        if self
            .interaction_scene
            .as_ref()
            .is_some_and(|snapshot| snapshot.revision() != self.scene.revision())
        {
            self.prepared = crate::prepared::PreparedScene::default();
        }
        if self.interaction_scene.as_ref().is_none_or(|snapshot| {
            snapshot.revision() != self.scene.revision()
                || snapshot.hovered() != self.scene.hovered()
                || snapshot.selected() != self.scene.selected()
        }) {
            self.interaction_scene = Some(self.scene.interaction_subset());
        }
        let scene = self
            .interaction_scene
            .as_ref()
            .ok_or(crate::error::Error::StaleGeneration)?;
        let mut selector = DetailSelector::new(LodBudget::new(12_000, 24_000)?);
        selector.set_projected(true);
        let view = View {
            surface_revision: self.surface_revision,
            settled: self.terrain_settled,
            detail: Some(selector.select(&self.camera, self.navigation_active)),
            moving: self.navigation_active,
        };
        self.object_view = Some(view);
        self.object_worker
            .update(scene, &self.camera, &self.surface, view, &mut self.prepared)
    }

    /// Whether the stationary interaction pass has published the current source revision.
    pub fn interaction_objects_current(&self) -> bool {
        self.stationary_terrain_ready()
            && self
                .interaction_scene
                .as_ref()
                .zip(self.object_view)
                .is_some_and(|(scene, view)| {
                    !view.moving
                        && view.surface_revision == self.surface_revision
                        && self.object_worker.current(scene, &self.camera, view)
                })
    }

    /// Report whether navigation is active. The next preparation poll uses the
    /// stationary budget after the host reports that motion has stopped.
    pub fn set_navigation_active(&mut self, active: bool) {
        self.navigation_active = active;
    }

    /// Whether the stationary view has published compatible CPU batches.
    pub fn objects_current(&self) -> bool {
        self.terrain_settled
            && !self.navigation_active
            && self.object_view.is_some_and(|view| {
                !view.moving
                    && view.surface_revision == self.surface_revision
                    && self.object_worker.current(&self.scene, &self.camera, view)
            })
    }

    /// Returns cumulative background preparation measurements for this globe.
    pub fn object_preparation_timing(&self) -> PreparationTiming {
        self.object_worker.timing()
    }

    pub fn surface(&self) -> &crate::draping::TileSurface {
        &self.surface
    }
    pub fn prepared_scene(&self) -> &crate::prepared::PreparedScene {
        &self.prepared
    }

    /// Builds the exact picking index before a host starts measuring input.
    pub fn warm_picking(&mut self) -> Result<()> {
        self.index.synchronize(&self.scene)?;
        Ok(())
    }

    /// Estimated bytes for the loaded tile payloads and prepared render batches.
    /// Excludes the loader's cache, index internals and allocator overhead.
    pub fn tracked_render_bytes(&self) -> u64 {
        let tiles: usize = self.loaded.values().map(|tile| tile.bytes()).sum();
        let batches: usize = self
            .prepared
            .batches()
            .map(|batch| {
                std::mem::size_of_val(batch.vertices.as_slice())
                    + std::mem::size_of_val(batch.indices.as_slice())
                    + std::mem::size_of_val(batch.object_ids.as_slice())
            })
            .sum();
        (tiles + batches) as u64
    }
    /// Moves to a control location without resetting the view generation.
    pub fn focus(&mut self, longitude: f64, latitude: f64, distance: f64) -> Result<()> {
        let camera = Camera::new(
            Geodetic::new(longitude, latitude, 0.0)?,
            distance,
            0.0,
            0.0,
            self.camera.viewport(),
            self.camera.projection(),
        )?;
        self.camera.reset(&camera)
    }
    /// Polls ready object batches and schedules preparation for a settled terrain.
    /// Returns only changed batch IDs. An empty result can mean a job is still
    /// running. Call again on later frames. Stale results are discarded.
    pub fn prepare_objects(&mut self) -> Result<Vec<crate::prepared::BatchId>> {
        let view = View {
            surface_revision: self.surface_revision,
            settled: self.terrain_settled,
            detail: self
                .detail_selector
                .as_mut()
                .map(|selector| selector.select(&self.camera, self.navigation_active)),
            moving: self.detail_selector.is_some() && self.navigation_active,
        };
        self.object_view = Some(view);
        self.object_worker.update(
            &self.scene,
            &self.camera,
            &self.surface,
            view,
            &mut self.prepared,
        )
    }
    pub fn point(
        &mut self,
        pixel: [f64; 2],
        select: bool,
    ) -> Result<crate::pick_result::PickResult> {
        self.index.synchronize(&self.scene)?;
        let tolerance = 2.0 * self.camera.distance() * self.camera.projection().tangent()
            / f64::from(self.camera.viewport().size()[1])
            * 5.0;
        let result = self.index.pick(
            &self.scene,
            self.camera.generation(),
            self.camera.ray(pixel)?,
            self.surface.as_ref(),
            tolerance,
        )?;
        result.apply(&mut self.scene, self.camera.generation(), select)?;
        Ok(result)
    }
}
