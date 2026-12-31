//! Geographic vector content for transparent terrain textures.
use crate::{
    error::{Error, Result},
    geodesy::Geodetic,
    scene::{Geometry, Object, ObjectId, Scene},
    tiles::TileKey,
};
use rstar::{AABB, Envelope, RTree, RTreeObject};
use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};

/// A geographic sector, with two roots and a north-west origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sector {
    level: u8,
    x: u32,
    y: u32,
}

impl Sector {
    pub(crate) fn address(self) -> (u8, u32, u32) {
        (self.level, self.x, self.y)
    }

    pub fn new(level: u8, x: u32, y: u32) -> Result<Self> {
        if level > 24 || x >= 2 << level || y >= 1 << level {
            return Err(Error::InvalidData("invalid overlay sector".into()));
        }
        Ok(Self { level, x, y })
    }

    pub fn terrain(key: &TileKey) -> Result<Self> {
        Self::new(key.level, key.x, key.y)
    }

    pub fn parent(self) -> Option<Self> {
        (self.level > 0).then(|| Self {
            level: self.level - 1,
            x: self.x / 2,
            y: self.y / 2,
        })
    }

    fn children(self) -> Option<[Self; 4]> {
        (self.level < 24).then(|| {
            std::array::from_fn(|i| Self {
                level: self.level + 1,
                x: self.x * 2 + i as u32 % 2,
                y: self.y * 2 + i as u32 / 2,
            })
        })
    }

    /// Returns disjoint screen-sized sectors for a close nadir view. Oblique
    /// views retain the terrain sector. The supplied limit bounds refinement.
    pub fn detail_regions(self, camera: &crate::camera::Camera, limit: usize) -> Vec<Self> {
        let target = camera.target();
        let tangent = camera.projection().tangent();
        let [width, height] = camera.viewport().size();
        let metres_per_pixel = 2.0 * camera.distance() * tangent / f64::from(height);
        if metres_per_pixel >= 0.2
            || limit == 0
            || target.latitude().abs() >= 80.0
            || -camera.frame()[2].dot(target.basis()[2]) < 0.995
        {
            return vec![self];
        }
        let [right, up, _] = camera.frame();
        let [east, north, _] = target.basis();
        let east_m = metres_per_pixel
            * (f64::from(width) * right.dot(east).abs() + f64::from(height) * up.dot(east).abs())
            * 0.65
            + 2.0;
        let north_m = metres_per_pixel
            * (f64::from(width) * right.dot(north).abs() + f64::from(height) * up.dot(north).abs())
            * 0.65
            + 2.0;
        let degrees = 180.0 / (std::f64::consts::PI * crate::geodesy::SEMI_MINOR);
        let half_lon = east_m * degrees / target.latitude().to_radians().cos();
        let half_lat = north_m * degrees;
        let maximum_span = metres_per_pixel * f64::from(INTERIOR_TEXELS) * 0.85 * degrees;
        let mut pending = vec![self];
        let mut regions = Vec::new();
        while let Some(sector) = pending.pop() {
            let [w, s, e, n] = sector.bounds();
            let delta =
                ((target.longitude() - (w + e) * 0.5 + 180.0).rem_euclid(360.0) - 180.0).abs();
            if delta > (e - w) * 0.5 + half_lon
                || target.latitude() + half_lat < s
                || target.latitude() - half_lat > n
            {
                continue;
            }
            if e - w > maximum_span
                && let Some(children) = sector.children()
            {
                pending.extend(children);
            } else {
                regions.push(sector);
                if regions.len() > limit {
                    return vec![self];
                }
            }
        }
        regions
    }

    /// Bounds as west, south, east and north in WGS84 degrees.
    pub fn bounds(self) -> [f64; 4] {
        let step = 180.0 / f64::from(1 << self.level);
        let west = -180.0 + f64::from(self.x) * step;
        let north = 90.0 - f64::from(self.y) * step;
        [west, north - step, west + step, north]
    }

    /// Maps this sector's normalized UV to a covering sector's UV.
    pub fn transform(self, ancestor: Self) -> Option<[f32; 4]> {
        let levels = self.level.checked_sub(ancestor.level)?;
        if self.x >> levels != ancestor.x || self.y >> levels != ancestor.y {
            return None;
        }
        let subdivisions = 1 << levels;
        let scale = 1.0 / subdivisions as f32;
        Some([
            (self.x % subdivisions) as f32 * scale,
            (self.y % subdivisions) as f32 * scale,
            scale,
            scale,
        ])
    }

    /// Conservative geographic intersection, including the texture border.
    pub fn may_contain(self, object: &Object) -> bool {
        self.may_contain_with_width(object, 20.0)
    }

    /// Also includes the part of a line ribbon within the sector.
    pub fn may_contain_with_width(self, object: &Object, line_width_m: f64) -> bool {
        let object = object_envelope(object);
        self.envelopes_with_width(line_width_m)
            .iter()
            .any(|sector| sector.intersects(&object))
    }

    /// Conservative screen and horizon test, allowing for terrain elevations.
    pub fn may_be_visible(self, camera: &crate::camera::Camera) -> bool {
        let [w, s, e, n] = self.bounds();
        let Ok(center) = Geodetic::new((w + e) * 0.5, (s + n) * 0.5, 0.0) else {
            return true;
        };
        let position = center.to_ecef();
        let radius = (e - w).to_radians() * crate::geodesy::SEMI_MAJOR * 0.75 + 15_000.0;
        (camera.eye() - position).dot(center.basis()[2]) >= -2.0 * radius
            && crate::lod::Field::new(camera).frustum(position, radius)
    }

    fn envelopes_with_width(self, width_m: f64) -> [AABB<[f64; 2]>; 3] {
        let [w, s, e, n] = self.bounds();
        let border = (e - w) * f64::from(BORDER_TEXELS + 3) / f64::from(INTERIOR_TEXELS);
        let half_lat = (width_m * 0.5 / crate::geodesy::SEMI_MINOR).to_degrees();
        let half_lon = half_lat / s.abs().max(n.abs()).to_radians().cos().abs().max(0.005);
        [-360.0, 0.0, 360.0].map(|offset| {
            AABB::from_corners(
                [w + offset - border - half_lon, s - border - half_lat],
                [e + offset + border + half_lon, n + border + half_lat],
            )
        })
    }
}

fn object_envelope(object: &Object) -> AABB<[f64; 2]> {
    let bounds = object.bounds();
    let radius = bounds.angular_radius
        + if matches!(object.geometry(), Geometry::Point(_)) {
            0.001
        } else {
            0.0
        };
    let latitude = bounds.latitude;
    let longitude_radius = if latitude.abs() + radius >= 90.0 {
        180.0
    } else {
        (radius.to_radians().sin() / latitude.to_radians().cos())
            .clamp(0.0, 1.0)
            .asin()
            .to_degrees()
    };
    AABB::from_corners(
        [bounds.longitude - longitude_radius, latitude - radius],
        [bounds.longitude + longitude_radius, latitude + radius],
    )
}

struct IndexedObject {
    envelope: AABB<[f64; 2]>,
    id: ObjectId,
}

impl RTreeObject for IndexedObject {
    type Envelope = AABB<[f64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

type SectorIndex = RTree<IndexedObject>;

#[derive(Debug)]
pub struct OverlayVertex {
    /// UV with a north-west origin, potentially outside the interior for clipping.
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub object: ObjectId,
}

#[derive(Debug, Default)]
pub struct SectorContent {
    pub vertices: Vec<OverlayVertex>,
    pub objects: BTreeSet<ObjectId>,
    pub has_lines: bool,
}

pub const INTERIOR_TEXELS: u32 = 512;
pub const BORDER_TEXELS: u32 = 2;

/// One bounded background job. Results carry their scene revision so a host
/// can discard them after an edit without blocking the render thread.
pub struct SectorWorker {
    sender: Option<SyncSender<SectorJob>>,
    results: Receiver<SectorResult>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct SectorJob {
    sector: Sector,
    scene: Scene,
    vertex_limit: usize,
    line_width_m: f64,
}

pub struct SectorResult {
    pub sector: Sector,
    pub revision: u64,
    pub elapsed: std::time::Duration,
    pub content: Result<SectorContent>,
    pub line_width_m: f64,
}

impl SectorWorker {
    pub fn new() -> Result<Self> {
        let (sender, jobs) = mpsc::sync_channel::<SectorJob>(1);
        let (finished, results) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("mercatia-overlay".into())
            .spawn(move || {
                let mut indexed: Option<(Scene, SectorIndex)> = None;
                while let Ok(SectorJob {
                    sector,
                    scene,
                    vertex_limit,
                    line_width_m,
                }) = jobs.recv()
                {
                    let start = std::time::Instant::now();
                    if indexed
                        .as_ref()
                        .is_none_or(|(snapshot, _)| !snapshot.same_objects(&scene))
                    {
                        let tree = RTree::bulk_load(
                            scene
                                .objects()
                                .map(|object| IndexedObject {
                                    envelope: object_envelope(object),
                                    id: object.id(),
                                })
                                .collect(),
                        );
                        indexed = Some((scene.clone(), tree));
                    }
                    let mut candidates = BTreeSet::new();
                    if let Some((_, tree)) = &indexed {
                        for envelope in sector.envelopes_with_width(line_width_m) {
                            candidates.extend(
                                tree.locate_in_envelope_intersecting(envelope)
                                    .map(|entry| entry.id),
                            );
                        }
                    }
                    let content = prepare(
                        &scene,
                        sector,
                        None,
                        Some(&candidates),
                        vertex_limit,
                        line_width_m,
                    );
                    if finished
                        .send(SectorResult {
                            sector,
                            revision: scene.revision(),
                            elapsed: start.elapsed(),
                            content,
                            line_width_m,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| Error::InvalidData(format!("cannot spawn overlay worker: {error}")))?;
        Ok(Self {
            sender: Some(sender),
            results,
            thread: Some(thread),
        })
    }

    /// Enqueues a snapshot. Call only when the previous result has been polled.
    pub fn request(
        &self,
        sector: Sector,
        scene: &Scene,
        vertex_limit: usize,
        line_width_m: f64,
    ) -> Result<()> {
        if !line_width_m.is_finite() || line_width_m <= 0.0 {
            return Err(Error::InvalidData("invalid overlay line width".into()));
        }
        self.sender
            .as_ref()
            .ok_or(Error::StaleGeneration)?
            .try_send(SectorJob {
                sector,
                scene: scene.clone(),
                vertex_limit,
                line_width_m,
            })
            .map_err(|error| Error::InvalidData(format!("cannot queue overlay sector: {error}")))
    }

    pub fn poll(&self) -> Result<Option<SectorResult>> {
        match self.results.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err(Error::InvalidData("overlay worker stopped".into()))
            }
        }
    }
}

impl Drop for SectorWorker {
    fn drop(&mut self) {
        self.sender.take();
        while let Some(thread) = self.thread.take() {
            // Drain the single outstanding result before joining.
            while !thread.is_finished() {
                let _ = self
                    .results
                    .recv_timeout(std::time::Duration::from_millis(5));
            }
            let _ = thread.join();
        }
    }
}

/// Prepare the triangle list in layer order. The caller clips when rasterizing
/// to the sector texture with its border. Empty content is a valid result.
/// When highlights are supplied, only those objects contribute to the pass.
pub fn prepare_sector(
    scene: &Scene,
    sector: Sector,
    highlights: Option<[Option<ObjectId>; 2]>,
    vertex_limit: usize,
) -> Result<SectorContent> {
    prepare(scene, sector, highlights, None, vertex_limit, 20.0)
}

fn prepare(
    scene: &Scene,
    sector: Sector,
    highlights: Option<[Option<ObjectId>; 2]>,
    candidates: Option<&BTreeSet<ObjectId>>,
    vertex_limit: usize,
    line_width_m: f64,
) -> Result<SectorContent> {
    let [west, south, east, north] = sector.bounds();
    let span = east - west;
    let center = (west + east) / 2.0;
    let texel = 1.0 / f64::from(INTERIOR_TEXELS);
    let margin = f64::from(BORDER_TEXELS) * texel;
    let project = |p: Geodetic| {
        let lon = center + (p.longitude() - center + 180.0).rem_euclid(360.0) - 180.0;
        [
            (lon - west) / span,
            (north - p.latitude()) / (north - south),
        ]
    };
    let palette = [
        [0.95, 0.25, 0.2, 1.0],
        [1.0, 0.8, 0.2, 1.0],
        [0.2, 0.9, 0.5, 1.0],
        [0.95, 0.5, 0.2, 1.0],
        [0.25, 0.6, 1.0, 1.0],
    ];
    let mut tile = SectorContent::default();
    for &layer in scene.layers() {
        let objects: Box<dyn Iterator<Item = _>> = match highlights {
            Some(ids) => Box::new(
                ids.into_iter()
                    .flatten()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .filter_map(|id| scene.object(id)),
            ),
            None => match candidates {
                Some(ids) => Box::new(ids.iter().filter_map(|&id| scene.object(id))),
                None => Box::new(scene.objects().filter(|object| sector.may_contain(object))),
            },
        };
        for object in objects.filter(|object| object.layer() == layer) {
            let color = match highlights {
                Some([_, Some(selected)]) if selected == object.id() => [1.0, 0.32, 0.75, 1.0],
                Some(_) => [1.0, 1.0, 0.45, 1.0],
                None => palette[object.id().0 as usize % palette.len()],
            };
            let start = tile.vertices.len();
            let mut emit = |triangle: [[f64; 2]; 3]| -> Result<()> {
                if (0..2).any(|axis| {
                    triangle.iter().all(|p| p[axis] < -margin)
                        || triangle.iter().all(|p| p[axis] > 1.0 + margin)
                }) {
                    return Ok(());
                }
                if tile.vertices.len().saturating_add(3) > vertex_limit {
                    return Err(Error::BudgetExceeded);
                }
                tile.vertices.extend(triangle.map(|uv| OverlayVertex {
                    uv: uv.map(|v| v as f32),
                    color,
                    object: object.id(),
                }));
                Ok(())
            };
            match object.geometry() {
                Geometry::Point(p) => {
                    let center = project(*p);
                    let period = 360.0 / span;
                    let ring = crate::geometry::circle(*p, 100.0, 24)?;
                    for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                        let a = continuous(project(a), center[0], period);
                        let b = continuous(project(b), center[0], period);
                        for offset in [-period, 0.0, period] {
                            emit([center, a, b].map(|[u, v]| [u + offset, v]))?;
                        }
                    }
                }
                Geometry::Line(points) => {
                    for pair in points.windows(2) {
                        let a = project(pair[0]);
                        let b = continuous(project(pair[1]), a[0], 360.0 / span);
                        for offset in [-360.0 / span, 0.0, 360.0 / span] {
                            let [a, b] = [[a[0] + offset, a[1]], [b[0] + offset, b[1]]];
                            let latitude = (pair[0].latitude() + pair[1].latitude()) * 0.5;
                            let metres =
                                glam::DVec2::new(latitude.to_radians().cos().abs().max(0.005), 1.0)
                                    * (span.to_radians() * crate::geodesy::SEMI_MINOR);
                            let d =
                                (glam::DVec2::from_array(b) - glam::DVec2::from_array(a)) * metres;
                            let side = d.perp().normalize_or_zero() * (line_width_m * 0.5) / metres;
                            let [p, q, r, s] = [
                                glam::DVec2::from_array(a) + side,
                                glam::DVec2::from_array(b) + side,
                                glam::DVec2::from_array(b) - side,
                                glam::DVec2::from_array(a) - side,
                            ]
                            .map(|point| point.to_array());
                            emit([p, q, r])?;
                            emit([p, r, s])?;
                        }
                    }
                }
                Geometry::Polygon { outer, holes } => {
                    let period = 360.0 / span;
                    let outer = ring(outer, project, period, 0.5, north, span);
                    let anchor = outer[0][0];
                    for offset in [-period, 0.0, period] {
                        if !intersects(&outer, offset, margin) {
                            continue;
                        }
                        let mut vertices = simplify(&outer, texel);
                        let mut starts = Vec::new();
                        for hole in holes {
                            starts.push(vertices.len());
                            vertices.extend(simplify(
                                &ring(hole, project, period, anchor, north, span),
                                texel,
                            ));
                        }
                        let coords: Vec<_> = vertices.iter().flatten().copied().collect();
                        let indices = earcutr::earcut(&coords, &starts, 2)
                            .map_err(|_| Error::InvalidGeometry("overlay triangulation failed"))?;
                        for t in indices.as_chunks::<3>().0 {
                            emit(
                                [t[0], t[1], t[2]]
                                    .map(|i| [vertices[i][0] + offset, vertices[i][1]]),
                            )?;
                        }
                    }
                }
            }
            if tile.vertices.len() > start {
                tile.objects.insert(object.id());
                tile.has_lines |= matches!(object.geometry(), Geometry::Line(_));
            }
        }
    }
    Ok(tile)
}

fn simplify(points: &[[f64; 2]], texel: f64) -> Vec<[f64; 2]> {
    let mut result = Vec::new();
    for &p in points {
        if result.last().is_none_or(|&previous| {
            glam::DVec2::from_array(previous).distance_squared(glam::DVec2::from_array(p))
                >= texel * texel
        }) {
            result.push(p);
        }
    }
    if result.len() < 3 {
        points.to_vec()
    } else {
        result
    }
}
fn intersects(points: &[[f64; 2]], offset: f64, margin: f64) -> bool {
    ![(0, offset), (1, 0.0)].into_iter().any(|(axis, offset)| {
        points.iter().all(|p| p[axis] + offset < -margin)
            || points.iter().all(|p| p[axis] + offset > 1.0 + margin)
    })
}

fn continuous(mut point: [f64; 2], anchor: f64, period: f64) -> [f64; 2] {
    point[0] += ((anchor - point[0]) / period).round() * period;
    point
}

fn ring(
    points: &[Geodetic],
    project: impl Fn(Geodetic) -> [f64; 2],
    period: f64,
    mut anchor: f64,
    north: f64,
    span: f64,
) -> Vec<[f64; 2]> {
    let polar_points = polar_outline(points);
    let points = polar_points.as_deref().unwrap_or(points);
    let mut vertices: Vec<_> = points
        .iter()
        .map(|&p| {
            let projected = continuous(project(p), anchor, period);
            anchor = projected[0];
            projected
        })
        .collect();
    let closing = continuous(vertices[0], anchor, period);
    if (closing[0] - vertices[0][0]).abs() > period * 0.5 {
        // A winding around a pole unwraps to an open strip. Close it at the
        // pole rather than introducing an edge across the opposite meridian.
        let latitude = points.iter().map(|p| p.latitude()).sum::<f64>();
        // Duplicating the fill into the sampling border avoids filtering
        // against transparent pixels at the singular latitude.
        let padding = 2.0 * f64::from(BORDER_TEXELS) / f64::from(INTERIOR_TEXELS);
        let pole_v = if latitude >= 0.0 {
            (north - 90.0) / span - padding
        } else {
            (north + 90.0) / span + padding
        };
        vertices.extend([closing, [closing[0], pole_v], [vertices[0][0], pole_v]]);
    }
    vertices
}

fn polar_outline(points: &[Geodetic]) -> Option<Vec<Geodetic>> {
    if !points.iter().any(|point| point.latitude().abs() >= 75.0) {
        return None;
    }
    let chart = crate::geometry::Chart::from_points(points).ok()?;
    let mut result = Vec::new();
    for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
        let longitudinal_span =
            ((b.longitude() - a.longitude() + 180.0).rem_euclid(360.0) - 180.0).abs();
        let parts = (longitudinal_span / 3.0).ceil().clamp(1.0, 32.0) as u32;
        result.push(a);
        if parts > 1 {
            let a = chart.project(a).ok()?;
            let b = chart.project(b).ok()?;
            for step in 1..parts {
                result.push(
                    chart
                        .unproject(a.lerp(b, f64::from(step) / f64::from(parts)))
                        .ok()?,
                );
            }
        }
    }
    Some(result)
}
