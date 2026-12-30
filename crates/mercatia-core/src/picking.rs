//! Exact CPU shape tests behind a spatial broad phase.
use crate::{
    camera::Ray,
    commands::Generation,
    draping::Surface,
    error::{Error, Result},
    geodesy::{Geodetic, SEMI_MAJOR},
    geometry::{Chart, PolygonMesh, triangulate},
    pick_result::{PickCoverage, PickResult},
    scene::{Geometry, ObjectId, Scene},
};
use glam::{DVec2, DVec3};
use rstar::{AABB, RTree, RTreeObject};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

/// Finds the first terrain intersection using a supplied conservative slope bound.
/// Height providers without a bound are rejected. Numerical/work exhaustion is explicit.
pub fn intersect_surface(ray: Ray, surface: &impl Surface) -> Result<Option<Geodetic>> {
    if !ray.origin.is_finite()
        || !ray.direction.is_finite()
        || ray.direction.length_squared() < 1e-20
    {
        return Err(Error::InvalidCoordinate("invalid picking ray"));
    }
    let direction = ray.direction.normalize();
    let slope = surface
        .slope_bound()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .ok_or_else(|| {
            Error::InvalidData("surface needs a conservative slope bound for picking".into())
        })?;
    let (min_height, max_height) = surface.height_bounds();
    if !min_height.is_finite()
        || !max_height.is_finite()
        || min_height > max_height
        || min_height < -100_000.0
        || max_height > 100_000_000.0
    {
        return Err(Error::InvalidData("invalid surface height bounds".into()));
    }
    let radius = SEMI_MAJOR + max_height.max(0.0) + 1.0;
    let b = ray.origin.dot(direction);
    let c = ray.origin.length_squared() - radius * radius;
    let discriminant = b * b - c;
    if discriminant < 0.0 {
        return Ok(None);
    }
    let end = -b + discriminant.sqrt();
    if end < 0.0 {
        return Ok(None);
    }
    let mut distance = (-b - discriminant.sqrt()).max(0.0);
    let residual = |t: f64| -> Result<(f64, Geodetic)> {
        let p = Geodetic::from_ecef(ray.origin + direction * t)?;
        let height = surface.height(p)?;
        if !height.is_finite() || height < min_height || height > max_height {
            return Err(Error::InvalidData(
                "surface violates declared height bounds".into(),
            ));
        }
        Ok((p.height() - height, p))
    };
    let (initial, _) = residual(distance)?;
    if initial < -0.001 {
        return Err(Error::InvalidCamera("camera ray starts below terrain"));
    }
    for _ in 0..8192 {
        let (value, position) = residual(distance)?;
        if value.abs() < 1e-8 {
            return Ok(Some(position));
        }
        let step = (value / (2.0 * (1.0 + slope))).max(0.001);
        let next = distance + step;
        if next > end {
            return Ok(None);
        }
        let (next_value, _) = residual(next)?;
        if next_value <= 0.0 {
            let mut low = distance;
            let mut high = next;
            for _ in 0..50 {
                if high - low <= 0.0001 {
                    break;
                }
                let middle = (low + high) * 0.5;
                if residual(middle)?.0 > 0.0 {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            return Ok(Some(residual((low + high) * 0.5)?.1));
        }
        distance = next;
    }
    Err(Error::BudgetExceeded)
}
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    id: ObjectId,
    part: u32,
    envelope: AABB<[f64; 3]>,
}
impl RTreeObject for Entry {
    type Envelope = AABB<[f64; 3]>;
    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}
enum Shape {
    Point(Geodetic),
    Line(Vec<(Chart, [DVec2; 2])>),
    Polygon(PolygonMesh),
}
struct Indexed {
    revision: u64,
    geometry: Arc<Geometry>,
    shape: Shape,
    entries: Vec<Entry>,
}
#[derive(Default)]
pub struct PickIndex {
    tree: RTree<Entry>,
    objects: BTreeMap<ObjectId, Indexed>,
    revision: u64,
    snapshot: Option<Scene>,
}
fn envelope(id: ObjectId, part: u32, points: &[Geodetic]) -> Result<Entry> {
    let chart = Chart::from_points(points)?;
    let center = chart.unproject(DVec2::ZERO)?.to_ecef();
    let mut radius = 1.0_f64;
    for p in points {
        radius = radius.max(p.with_height(0.0)?.to_ecef().distance(center) + 1.0);
    }
    Ok(Entry {
        id,
        part,
        envelope: AABB::from_corners(
            (center - DVec3::splat(radius)).to_array(),
            (center + DVec3::splat(radius)).to_array(),
        ),
    })
}
impl PickIndex {
    /// Rebuilds only changed objects. Invalid replacements leave the index unchanged.
    pub fn synchronize(&mut self, scene: &Scene) -> Result<usize> {
        if self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.same_objects(scene))
        {
            self.revision = scene.revision();
            return Ok(0);
        }
        let mut changed = Vec::new();
        for object in scene.objects() {
            if self.objects.get(&object.id()).is_some_and(|o| {
                o.revision == object.revision()
                    && Arc::ptr_eq(&o.geometry, object.geometry_snapshot())
            }) {
                continue;
            }
            let mut entries = Vec::new();
            let shape = match object.geometry() {
                Geometry::Point(p) => {
                    entries.push(envelope(object.id(), 0, &[*p])?);
                    Shape::Point(*p)
                }
                Geometry::Line(points) => {
                    let mut segments = Vec::new();
                    for (i, pair) in points.windows(2).enumerate() {
                        if pair[0] == pair[1] {
                            continue;
                        }
                        let chart = Chart::from_points(pair)?;
                        let p = [chart.project(pair[0])?, chart.project(pair[1])?];
                        entries.push(envelope(object.id(), i as u32, pair)?);
                        segments.push((chart, p));
                    }
                    Shape::Line(segments)
                }
                Geometry::Polygon { outer, holes } => {
                    let mesh = triangulate(object.id(), outer, holes)?;
                    entries.push(envelope(object.id(), 0, outer)?);
                    Shape::Polygon(mesh)
                }
            };
            changed.push((
                object.id(),
                Indexed {
                    revision: object.revision(),
                    geometry: object.geometry_snapshot().clone(),
                    shape,
                    entries,
                },
            ));
        }
        let count = changed.len();
        let removed: Vec<_> = self
            .objects
            .keys()
            .filter(|&&id| scene.object(id).is_none())
            .copied()
            .collect();
        for id in removed.into_iter().chain(changed.iter().map(|(id, _)| *id)) {
            if let Some(old) = self.objects.remove(&id) {
                for entry in old.entries {
                    self.tree.remove(&entry);
                }
            }
        }
        if self.objects.is_empty() {
            self.tree = RTree::bulk_load(
                changed
                    .iter()
                    .flat_map(|(_, new)| new.entries.iter().cloned())
                    .collect(),
            );
            self.objects.extend(changed);
        } else {
            for (id, new) in changed {
                for entry in &new.entries {
                    self.tree.insert(entry.clone());
                }
                self.objects.insert(id, new);
            }
        }
        self.revision = scene.revision();
        self.snapshot = Some(scene.clone());
        Ok(count)
    }
    /// Tolerance is ground metres, used only for point and line hit areas.
    pub fn pick(
        &self,
        scene: &Scene,
        view: u64,
        ray: Ray,
        surface: &impl Surface,
        tolerance_m: f64,
    ) -> Result<PickResult> {
        if self.revision != scene.revision()
            || self
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| !snapshot.same_objects(scene))
        {
            return Err(Error::StaleGeneration);
        }
        if !tolerance_m.is_finite() || tolerance_m < 0.0 {
            return Err(Error::InvalidCoordinate("invalid pick tolerance"));
        }
        let generation = Generation {
            scene: scene.revision(),
            view,
        };
        let position = match intersect_surface(ray, surface) {
            Ok(p) => p,
            Err(Error::MissingCoverage) => {
                return Ok(PickResult {
                    generation,
                    object: None,
                    position: None,
                    coverage: PickCoverage::Missing,
                });
            }
            Err(error) => return Err(error),
        };
        let Some(position) = position else {
            return Ok(PickResult {
                generation,
                object: None,
                position: None,
                coverage: PickCoverage::NoIntersection,
            });
        };
        let point = position.with_height(0.0)?.to_ecef();
        let tolerance = DVec3::splat(tolerance_m);
        let area = AABB::from_corners(
            (point - tolerance).to_array(),
            (point + tolerance).to_array(),
        );
        let mut tested = HashSet::new();
        let mut matches = Vec::new();
        for entry in self.tree.locate_in_envelope_intersecting(area) {
            if !tested.insert(entry.id) {
                continue;
            }
            let Some(indexed) = self.objects.get(&entry.id) else {
                continue;
            };
            let matches_shape = match &indexed.shape {
                Shape::Point(p) => p.with_height(0.0)?.to_ecef().distance(point) <= tolerance_m,
                Shape::Polygon(mesh) => mesh.contains(position)?,
                Shape::Line(segments) => segments.iter().any(|(chart, [a, b])| {
                    let Ok(p) = chart.project(position) else {
                        return false;
                    };
                    let edge = *b - *a;
                    let fraction = ((p - *a).dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
                    p.distance(*a + edge * fraction) <= tolerance_m
                }),
            };
            if matches_shape && let Some(object) = scene.object(entry.id) {
                let layer = scene
                    .layers()
                    .iter()
                    .position(|&id| id == object.layer())
                    .unwrap_or(0);
                matches.push((std::cmp::Reverse(layer), entry.id));
            }
        }
        matches.sort_unstable();
        Ok(PickResult {
            generation,
            object: matches.first().map(|(_, id)| *id),
            position: Some(position),
            coverage: PickCoverage::Available,
        })
    }
}
