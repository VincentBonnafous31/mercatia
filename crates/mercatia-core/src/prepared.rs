//! CPU render fragments grouped by geographic tile and layer.
use crate::{
    draping::{DrapeOptions, Surface, drape_with_detail},
    error::{Error, Result},
    geodesy::{Geodetic, local_f32},
    geometry::{Chart, circle, triangulate},
    lod::{Detail, Field, ObjectCounts},
    scene::{Geometry, LayerId, Object, ObjectId, Scene},
};
use glam::{DVec2, DVec3};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatchId {
    pub level: u8,
    pub x: u32,
    pub y: u32,
    pub layer: LayerId,
}
impl BatchId {
    pub fn origin(self) -> Result<DVec3> {
        let step = 180.0 / f64::from(1_u32 << self.level);
        Geodetic::new(
            -180.0 + (f64::from(self.x) + 0.5) * step,
            90.0 - (f64::from(self.y) + 0.5) * step,
            0.0,
        )
        .map(Geodetic::to_ecef)
    }
}
#[derive(Debug, Clone)]
pub struct ObjectVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
    pub object: ObjectId,
}
#[derive(Debug, Clone)]
pub struct RenderFragment {
    pub tile: BatchId,
    pub object: ObjectId,
    pub origin: DVec3,
    /// Greatest subdivision depth of any triangle in this fragment.
    pub detail: u8,
    pub revision: u64,
    pub vertices: Vec<ObjectVertex>,
    pub indices: Vec<u32>,
}
#[derive(Debug, Clone)]
pub struct ObjectBatch {
    pub id: BatchId,
    pub origin: DVec3,
    pub revision: u64,
    pub object_ids: Vec<ObjectId>,
    pub vertices: Vec<ObjectVertex>,
    pub indices: Vec<u32>,
}
struct PreparedObject {
    revision: u64,
    geometry: Arc<Geometry>,
    layer: LayerId,
    fragments: Vec<RenderFragment>,
    options: DrapeOptions,
    line_width_m: f64,
    vertices: usize,
}
#[derive(Default, Clone)]
pub struct PreparedScene {
    objects: Arc<BTreeMap<ObjectId, Arc<PreparedObject>>>,
    batches: Arc<BTreeMap<BatchId, Arc<ObjectBatch>>>,
    surface_revision: Option<u64>,
    revision: u64,
    counts: ObjectCounts,
    budget_limited: bool,
}
fn object_meshes(
    object: &Object,
    surface: &impl Surface,
    options: DrapeOptions,
    line_width_m: f64,
) -> Result<Vec<(crate::draping::DrapedMesh, Vec<u8>)>> {
    let mut shapes = Vec::new();
    match object.geometry() {
        Geometry::Polygon { outer, holes } => shapes.push(triangulate(object.id(), outer, holes)?),
        Geometry::Point(point) => {
            shapes.push(triangulate(object.id(), &circle(*point, 100.0, 24)?, &[])?)
        }
        Geometry::Line(points) => {
            for pair in points.windows(2) {
                if pair[0] == pair[1] {
                    continue;
                }
                let chart = Chart::from_points(pair)?;
                let a = chart.project(pair[0])?;
                let b = chart.project(pair[1])?;
                let edge = (b - a).normalize();
                let side = DVec2::new(-edge.y, edge.x) * (line_width_m * 0.5);
                let ring = [a + side, b + side, b - side, a - side]
                    .into_iter()
                    .map(|p| chart.unproject(p))
                    .collect::<Result<Vec<_>>>()?;
                shapes.push(triangulate(object.id(), &ring, &[])?);
            }
        }
    }
    shapes
        .iter()
        .map(|shape| {
            let mut details = Vec::new();
            let mesh = drape_with_detail(shape, surface, options, |depth| details.push(depth))?;
            Ok((mesh, details))
        })
        .collect()
}
fn prepare(
    object: &Object,
    surface: &impl Surface,
    options: DrapeOptions,
    line_width_m: f64,
) -> Result<PreparedObject> {
    let mut fragments: BTreeMap<BatchId, RenderFragment> = BTreeMap::new();
    let palette = [
        [0.95, 0.25, 0.2, 1.0],
        [1.0, 0.8, 0.2, 1.0],
        [0.2, 0.9, 0.5, 1.0],
        [0.95, 0.5, 0.2, 1.0],
        [0.25, 0.6, 1.0, 1.0],
    ];
    let color = palette[object.id().0 as usize % palette.len()];
    for (mesh, details) in object_meshes(object, surface, options, line_width_m)? {
        for (triangle, detail) in mesh.indices.as_chunks::<3>().0.iter().zip(details) {
            let positions = [
                mesh.positions[triangle[0] as usize],
                mesh.positions[triangle[1] as usize],
                mesh.positions[triangle[2] as usize],
            ];
            let center = Geodetic::from_ecef((positions[0] + positions[1] + positions[2]) / 3.0)?;
            let level = 8;
            let step = 180.0 / f64::from(1_u32 << level);
            let id = BatchId {
                level,
                x: ((center.longitude() + 180.0) / step).floor() as u32,
                y: (((90.0 - center.latitude()) / step).floor() as u32).min((1 << level) - 1),
                layer: object.layer(),
            };
            let origin = id.origin()?;
            let fragment = fragments.entry(id).or_insert_with(|| RenderFragment {
                tile: id,
                object: object.id(),
                origin,
                detail,
                revision: object.revision(),
                vertices: vec![],
                indices: vec![],
            });
            fragment.detail = fragment.detail.max(detail);
            let base = fragment.vertices.len() as u32;
            for position in positions {
                // Leave a centimetre of clearance for local f32 rounding and
                // competing terrain chords. Geographic picking uses the ground.
                fragment.vertices.push(ObjectVertex {
                    position: local_f32(position + 0.01 * position.normalize(), origin)?,
                    color,
                    object: object.id(),
                });
            }
            fragment.indices.extend([base, base + 1, base + 2]);
        }
    }
    Ok(PreparedObject {
        revision: object.revision(),
        geometry: object.geometry_snapshot().clone(),
        layer: object.layer(),
        vertices: fragments
            .values()
            .map(|fragment| fragment.vertices.len())
            .sum(),
        fragments: fragments.into_values().collect(),
        options,
        line_width_m,
    })
}
impl PreparedScene {
    /// Unique source identities and vertex count of the published CPU batches.
    pub fn counts(&self) -> ObjectCounts {
        self.counts
    }

    /// Whether preparation omitted work to respect the configured vertex limit.
    pub fn budget_limited(&self) -> bool {
        self.budget_limited
    }

    pub fn batches(&self) -> impl Iterator<Item = &ObjectBatch> {
        self.batches.values().map(Arc::as_ref)
    }
    pub fn batch(&self, id: &BatchId) -> Option<&ObjectBatch> {
        self.batches.get(id).map(Arc::as_ref)
    }
    pub(crate) fn changes_from(&self, previous: &Self) -> Vec<BatchId> {
        self.batches
            .iter()
            .filter(|(id, batch)| {
                previous
                    .batches
                    .get(id)
                    .is_none_or(|old| !Arc::ptr_eq(old, batch))
            })
            .map(|(&id, _)| id)
            .chain(
                previous
                    .batches
                    .keys()
                    .filter(|id| !self.batches.contains_key(id))
                    .copied(),
            )
            .collect()
    }
    /// Returns only invalidated batch keys, including deleted batches.
    /// Call from a CPU worker for large scenes. max_vertices bounds the entire prepared scene.
    pub fn update(
        &mut self,
        scene: &Scene,
        surface: &impl Surface,
        surface_revision: u64,
        options: DrapeOptions,
    ) -> Result<Vec<BatchId>> {
        self.update_with_line_width(scene, surface, surface_revision, options, 20.0)
    }
    /// Prepares render ribbons with a positive, finite full width in metres.
    /// This affects rendering only; source geometry and picking remain unchanged.
    /// A width change invalidates prepared batches. Invalid widths return an error.
    pub fn update_with_line_width(
        &mut self,
        scene: &Scene,
        surface: &impl Surface,
        surface_revision: u64,
        options: DrapeOptions,
        line_width_m: f64,
    ) -> Result<Vec<BatchId>> {
        self.update_objects(
            scene.objects().map(|object| (object, options)),
            surface,
            surface_revision,
            line_width_m,
            (options.max_vertices, false),
            || false,
        )
    }

    pub(crate) fn update_detail(
        &mut self,
        scene: &Scene,
        field: &Field,
        surface: &impl Surface,
        surface_revision: u64,
        detail: Detail,
        cancelled: impl Fn() -> bool,
    ) -> Result<Vec<BatchId>> {
        let is_local = |object: &Object| {
            Some(object.id()) == scene.selected() || Some(object.id()) == scene.hovered()
        };
        let mut candidates: Vec<_> = scene
            .objects()
            .filter(|object| field.intersects(object))
            .map(|object| (object, is_local(object), field.priority(object)))
            .collect();
        candidates.sort_unstable_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.2.total_cmp(&b.2))
                .then_with(|| a.0.id().cmp(&b.0.id()))
        });
        self.update_objects(
            candidates.into_iter().map(|(object, local, _)| {
                let mut options = detail.options(local);
                let bounds = object.bounds();
                if bounds.latitude.abs() + bounds.angular_radius >= 75.0 {
                    // Keep the draping control's established edge tolerance at
                    // high latitudes where the source terrain grid converges.
                    options.max_edge_m = options.max_edge_m.min(1_024.0);
                }
                (object, options)
            }),
            surface,
            surface_revision,
            detail.line_width(),
            (detail.vertex_limit(), true),
            cancelled,
        )
    }

    fn update_objects<'a>(
        &mut self,
        objects: impl Iterator<Item = (&'a Object, DrapeOptions)>,
        surface: &impl Surface,
        surface_revision: u64,
        line_width_m: f64,
        (vertex_limit, bounded): (usize, bool),
        cancelled: impl Fn() -> bool,
    ) -> Result<Vec<BatchId>> {
        if !line_width_m.is_finite() || line_width_m <= 0.0 {
            return Err(Error::InvalidGeometry("invalid render line width"));
        }
        let rebuild = self.surface_revision != Some(surface_revision);
        let mut pending = BTreeMap::new();
        let mut kept = BTreeSet::new();
        let mut dirty = BTreeSet::new();
        let mut count = 0;
        let mut budget_limited = false;
        for (object, options) in objects {
            if cancelled() {
                return Err(Error::StaleGeneration);
            }
            let remaining = vertex_limit - count;
            if remaining < 3 && bounded {
                budget_limited = true;
                break;
            }
            if let Some(old) = self.objects.get(&object.id()).filter(|old| {
                !rebuild
                    && old.revision == object.revision()
                    && old.layer == object.layer()
                    && DrapeOptions {
                        max_vertices: options.max_vertices,
                        ..old.options
                    } == options
                    && old.line_width_m == line_width_m
                    && Arc::ptr_eq(&old.geometry, object.geometry_snapshot())
            }) {
                if old.vertices <= remaining {
                    count += old.vertices;
                    kept.insert(object.id());
                } else if bounded {
                    budget_limited = true;
                } else {
                    return Err(Error::BudgetExceeded);
                }
                continue;
            }
            let limits = DrapeOptions {
                max_vertices: options.max_vertices.min(remaining),
                ..options
            };
            if remaining < 3 {
                return Err(Error::BudgetExceeded);
            }
            let mut new = match prepare(object, surface, limits, line_width_m) {
                Ok(new) if new.vertices <= remaining => new,
                Ok(_) | Err(Error::BudgetExceeded) if bounded => {
                    budget_limited = true;
                    continue;
                }
                Ok(_) | Err(Error::BudgetExceeded) => return Err(Error::BudgetExceeded),
                Err(Error::MissingCoverage) if bounded => continue,
                Err(Error::MissingCoverage) => return Err(Error::MissingCoverage),
                Err(other) => {
                    return Err(Error::InvalidData(format!(
                        "object {} preparation: {other}",
                        object.id().0
                    )));
                }
            };
            new.options = options;
            count += new.vertices;
            if let Some(old) = self.objects.get(&object.id()) {
                dirty.extend(old.fragments.iter().map(|f| f.tile));
            }
            dirty.extend(new.fragments.iter().map(|f| f.tile));
            pending.insert(object.id(), Arc::new(new));
        }
        if cancelled() {
            return Err(Error::StaleGeneration);
        }
        let removed: Vec<_> = self
            .objects
            .keys()
            .filter(|id| !kept.contains(id) && !pending.contains_key(id))
            .copied()
            .collect();
        for id in &removed {
            if let Some(old) = self.objects.get(id) {
                dirty.extend(old.fragments.iter().map(|f| f.tile));
            }
        }
        self.counts = ObjectCounts {
            objects: kept.len() + pending.len(),
            vertices: count,
        };
        self.budget_limited = budget_limited;
        if dirty.is_empty() && pending.is_empty() && removed.is_empty() {
            return Ok(vec![]);
        }
        let revision = self.revision.checked_add(1).ok_or(Error::BudgetExceeded)?;
        let objects = Arc::make_mut(&mut self.objects);
        for id in removed {
            objects.remove(&id);
        }
        objects.extend(pending);
        let mut replacements = BTreeMap::new();
        for &id in &dirty {
            replacements.insert(
                id,
                ObjectBatch {
                    id,
                    origin: id.origin()?,
                    revision,
                    object_ids: vec![],
                    vertices: vec![],
                    indices: vec![],
                },
            );
        }
        for (&object_id, object) in objects.iter().rev() {
            for fragment in &object.fragments {
                if let Some(batch) = replacements.get_mut(&fragment.tile) {
                    let base = batch.vertices.len() as u32;
                    batch.vertices.extend_from_slice(&fragment.vertices);
                    batch
                        .indices
                        .extend(fragment.indices.iter().map(|i| i + base));
                    batch.object_ids.push(object_id);
                }
            }
        }
        let batches = Arc::make_mut(&mut self.batches);
        for (id, batch) in replacements {
            if batch.vertices.is_empty() {
                batches.remove(&id);
            } else {
                batches.insert(id, Arc::new(batch));
            }
        }
        self.surface_revision = Some(surface_revision);
        self.revision = revision;
        Ok(dirty.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl Surface for Flat {
        fn height(&self, _: Geodetic) -> Result<f64> {
            Ok(0.0)
        }
    }

    #[test]
    fn fragments_record_actual_subdivision_depth() {
        let id = ObjectId(1);
        let layer = LayerId(0);
        let mut scene = Scene::default();
        scene.add_layer(layer).unwrap();
        let outer = [(1.0, 1.0), (1.001, 1.0), (1.001, 1.001), (1.0, 1.001)]
            .map(|(lon, lat)| Geodetic::new(lon, lat, 0.0).unwrap())
            .to_vec();
        scene
            .insert(
                id,
                layer,
                Geometry::Polygon {
                    outer,
                    holes: vec![],
                },
            )
            .unwrap();
        let mut prepared = PreparedScene::default();
        let coarse = DrapeOptions {
            max_edge_m: 500.0,
            ..Default::default()
        };
        prepared.update(&scene, &Flat, 0, coarse).unwrap();
        assert_eq!(prepared.objects[&id].fragments[0].detail, 0);
        let fine = DrapeOptions {
            max_edge_m: 20.0,
            ..coarse
        };
        prepared.update(&scene, &Flat, 0, fine).unwrap();
        let fragment = &prepared.objects[&id].fragments[0];
        assert_eq!(fragment.detail, 3);
        assert_eq!(fragment.object, id);
    }

    #[test]
    fn budget_prioritizes_the_selected_object_and_restores_neighbors() {
        use crate::{
            camera::{Camera, Projection, Viewport},
            lod::{DetailSelector, LodBudget},
        };
        let target = Geodetic::new(1.0, 1.0, 0.0).unwrap();
        let camera = Camera::new(
            target,
            10_000.0,
            0.0,
            0.0,
            Viewport::new(1000, 1000).unwrap(),
            Projection::new(45.0, 0.1, 100_000.0).unwrap(),
        )
        .unwrap();
        let mut scene = Scene::default();
        let layer = LayerId(0);
        scene.add_layer(layer).unwrap();
        for id in 1_u32..=2 {
            let lon = 1.0 + f64::from(id) * 0.001;
            let outer = [(lon, 1.0), (lon + 0.0001, 1.0), (lon, 1.0001)]
                .map(|(lon, lat)| Geodetic::new(lon, lat, 0.0).unwrap())
                .to_vec();
            scene
                .insert(
                    ObjectId(u64::from(id)),
                    layer,
                    Geometry::Polygon {
                        outer,
                        holes: vec![],
                    },
                )
                .unwrap();
        }
        scene.select(Some(ObjectId(2))).unwrap();
        let mut prepared = PreparedScene::default();
        let mut selector = DetailSelector::new(LodBudget::new(3, 6).unwrap());
        prepared
            .update_detail(
                &scene,
                &Field::new(&camera),
                &Flat,
                1,
                selector.select(&camera, true),
                || false,
            )
            .unwrap();
        assert!(prepared.budget_limited());
        assert_eq!(
            prepared.counts(),
            ObjectCounts {
                objects: 1,
                vertices: 3
            }
        );
        assert_eq!(prepared.batches().next().unwrap().object_ids, [ObjectId(2)]);

        prepared
            .update_detail(
                &scene,
                &Field::new(&camera),
                &Flat,
                1,
                selector.select(&camera, false),
                || false,
            )
            .unwrap();
        assert!(!prepared.budget_limited());
        assert_eq!(
            prepared.counts(),
            ObjectCounts {
                objects: 2,
                vertices: 6
            }
        );
        assert_eq!(scene.selected(), Some(ObjectId(2)));
        let current = prepared.counts();
        assert!(matches!(
            prepared.update_detail(
                &scene,
                &Field::new(&camera),
                &Flat,
                2,
                selector.select(&camera, false),
                || true
            ),
            Err(Error::StaleGeneration)
        ));
        assert_eq!(prepared.counts(), current);
    }
}
