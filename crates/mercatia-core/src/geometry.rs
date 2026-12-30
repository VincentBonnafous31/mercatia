//! Local geographic geometry, holes, polar charts and antimeridian fragments.
use crate::{
    error::{Error, Result},
    geodesy::{FLATTENING, Geodetic, SEMI_MAJOR, SEMI_MINOR},
    scene::ObjectId,
};
use glam::{DVec2, DVec3};

/// A gnomonic chart centred on a polygon. Its domain is one open hemisphere.
/// Edges are straight in this chart, corresponding to geocentric great-circle arcs.
#[derive(Debug, Clone)]
pub struct Chart {
    normal: DVec3,
    east: DVec3,
    north: DVec3,
}
impl Chart {
    pub fn from_points(points: &[Geodetic]) -> Result<Self> {
        if points.is_empty() {
            return Err(Error::InvalidGeometry("empty chart"));
        }
        let sum: DVec3 = points.iter().map(|p| p.to_ecef().normalize()).sum();
        let normal = sum
            .try_normalize()
            .ok_or(Error::InvalidGeometry("ambiguous hemispheric extent"))?;
        let east = if normal.z.abs() > 0.999999 {
            DVec3::Y
        } else {
            DVec3::Z.cross(normal).normalize()
        };
        let north = normal.cross(east);
        let chart = Self {
            normal,
            east,
            north,
        };
        for point in points {
            chart.project(*point)?;
        }
        Ok(chart)
    }
    pub fn project(&self, point: Geodetic) -> Result<DVec2> {
        let v = point.with_height(0.0)?.to_ecef().normalize();
        let denominator = v.dot(self.normal);
        if denominator <= 1e-6 {
            return Err(Error::InvalidGeometry("position outside local hemisphere"));
        }
        Ok(DVec2::new(v.dot(self.east), v.dot(self.north)) * (SEMI_MAJOR / denominator))
    }
    /// Inverse on the WGS84 ellipsoid at zero ellipsoidal height.
    pub fn unproject(&self, point: DVec2) -> Result<Geodetic> {
        if !point.is_finite() {
            return Err(Error::InvalidGeometry("nonfinite chart coordinate"));
        }
        let v = (self.normal
            + self.east * (point.x / SEMI_MAJOR)
            + self.north * (point.y / SEMI_MAJOR))
            .normalize();
        let radius = 1.0
            / ((v.x * v.x + v.y * v.y) / (SEMI_MAJOR * SEMI_MAJOR)
                + v.z * v.z / (SEMI_MINOR * SEMI_MINOR))
                .sqrt();
        Geodetic::from_ecef(v * radius)?.with_height(0.0)
    }
}
#[derive(Debug, Clone)]
pub struct LineFragment {
    pub id: ObjectId,
    pub points: Vec<[f64; 3]>,
}
/// Splits linearly interpolated longitude/latitude segments at ±180 degrees.
/// Explicit seam endpoints may be +180, unlike stored Geodetic longitudes.
pub fn split_line(id: ObjectId, points: &[Geodetic]) -> Result<Vec<LineFragment>> {
    if points.len() < 2 {
        return Err(Error::InvalidGeometry("line needs two positions"));
    }
    let to_array = |p: Geodetic| [p.longitude(), p.latitude(), p.height()];
    let mut fragments = Vec::new();
    let mut current = vec![to_array(points[0])];
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let delta = (b.longitude() - a.longitude() + 180.0).rem_euclid(360.0) - 180.0;
        let start = current.last().map_or(a.longitude(), |p| p[0]);
        let end = start + delta;
        if !(-180.0..=180.0).contains(&end) {
            let seam = if end > 180.0 { 180.0 } else { -180.0 };
            let t = if delta == 0.0 {
                0.0
            } else {
                (seam - start) / delta
            };
            let cross = [
                seam,
                a.latitude() + (b.latitude() - a.latitude()) * t,
                a.height() + (b.height() - a.height()) * t,
            ];
            if t > 1e-14 {
                current.push(cross);
            }
            if current.len() >= 2 {
                fragments.push(LineFragment {
                    id,
                    points: current,
                });
            }
            current = vec![[-seam, cross[1], cross[2]], to_array(b)];
        } else {
            let point = [end, b.latitude(), b.height()];
            if current.last() != Some(&point) {
                current.push(point);
            }
        }
    }
    if current.len() >= 2 {
        fragments.push(LineFragment {
            id,
            points: current,
        });
    }
    if fragments.is_empty() {
        return Err(Error::InvalidGeometry("degenerate line"));
    }
    Ok(fragments)
}
fn cross(a: DVec2, b: DVec2) -> f64 {
    a.perp_dot(b)
}
fn signed_area(ring: &[DVec2]) -> f64 {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
        .map(|(&a, &b)| cross(a, b))
        .sum::<f64>()
        * 0.5
}
fn on_segment(p: DVec2, a: DVec2, b: DVec2) -> bool {
    let edge = b - a;
    let length = edge.length();
    length > 0.0
        && cross(edge, p - a).abs() <= 1e-7 * length
        && (p - a).dot(edge) >= -1e-7 * length
        && (p - b).dot(edge) <= 1e-7 * length
}
fn intersects(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let ab = b - a;
    let cd = d - c;
    let x = cross(ab, c - a);
    let y = cross(ab, d - a);
    let z = cross(cd, a - c);
    let w = cross(cd, b - c);
    (x * y < 0.0 && z * w < 0.0)
        || on_segment(c, a, b)
        || on_segment(d, a, b)
        || on_segment(a, c, d)
        || on_segment(b, c, d)
}
/// -1 outside, 0 boundary, +1 inside.
fn location(point: DVec2, ring: &[DVec2]) -> i8 {
    let mut inside = false;
    for (&a, &b) in ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
    {
        if on_segment(point, a, b) {
            return 0;
        }
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    if inside { 1 } else { -1 }
}
fn validate_ring(ring: &[DVec2]) -> Result<()> {
    if ring.len() < 3 || signed_area(ring).abs() < 1e-6 {
        return Err(Error::InvalidGeometry("degenerate ring"));
    }
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        if a.distance(b) < 1e-7 {
            return Err(Error::InvalidGeometry("duplicate ring vertex"));
        }
        for j in i + 1..ring.len() {
            if j == i + 1 || (i == 0 && j == ring.len() - 1) {
                continue;
            }
            if intersects(a, b, ring[j], ring[(j + 1) % ring.len()]) {
                return Err(Error::InvalidGeometry("self-intersecting ring"));
            }
        }
    }
    Ok(())
}
fn rings_intersect(a: &[DVec2], b: &[DVec2]) -> bool {
    a.iter()
        .zip(a.iter().cycle().skip(1))
        .take(a.len())
        .any(|(&a0, &a1)| {
            b.iter()
                .zip(b.iter().cycle().skip(1))
                .take(b.len())
                .any(|(&b0, &b1)| intersects(a0, a1, b0, b1))
        })
}
#[derive(Debug, Clone)]
pub struct PolygonMesh {
    pub id: ObjectId,
    pub chart: Chart,
    pub vertices: Vec<DVec2>,
    pub indices: Vec<u32>,
    pub area: f64,
    outer: Vec<DVec2>,
    holes: Vec<Vec<DVec2>>,
}
impl PolygonMesh {
    /// Exterior boundaries belong to the polygon; hole boundaries are excluded.
    pub fn contains(&self, point: Geodetic) -> Result<bool> {
        let Ok(point) = self.chart.project(point) else {
            return Ok(false);
        };
        Ok(location(point, &self.outer) >= 0 && self.holes.iter().all(|h| location(point, h) < 0))
    }
    pub fn triangle_area(&self) -> f64 {
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                cross(
                    self.vertices[t[1] as usize] - self.vertices[t[0] as usize],
                    self.vertices[t[2] as usize] - self.vertices[t[0] as usize],
                )
                .abs()
                    * 0.5
            })
            .sum()
    }
    /// Clips each filled triangle in chart metres, so holes and disconnected pieces survive.
    pub fn clip(&self, min: DVec2, max: DVec2) -> Result<Vec<PolygonFragment>> {
        if !min.is_finite() || !max.is_finite() || min.x >= max.x || min.y >= max.y {
            return Err(Error::InvalidGeometry("invalid clipping rectangle"));
        }
        let mut fragments = Vec::new();
        for triangle in self.indices.as_chunks::<3>().0.iter() {
            let mut ring: Vec<_> = triangle
                .iter()
                .map(|&i| self.vertices[i as usize])
                .collect();
            for (axis, bound, sign) in [
                (0, min.x, 1.0),
                (0, max.x, -1.0),
                (1, min.y, 1.0),
                (1, max.y, -1.0),
            ] {
                let input = std::mem::take(&mut ring);
                if input.is_empty() {
                    break;
                }
                for (&a, &b) in input
                    .iter()
                    .zip(input.iter().cycle().skip(1))
                    .take(input.len())
                {
                    let da = (a[axis] - bound) * sign;
                    let db = (b[axis] - bound) * sign;
                    if da >= 0.0 {
                        ring.push(a);
                    }
                    if (da >= 0.0) != (db >= 0.0) {
                        ring.push(a + (b - a) * (da / (da - db)));
                    }
                }
            }
            if ring.len() >= 3 && signed_area(&ring).abs() > 1e-8 {
                fragments.push(PolygonFragment { id: self.id, ring });
            }
        }
        Ok(fragments)
    }
}
#[derive(Debug, Clone)]
pub struct PolygonFragment {
    pub id: ObjectId,
    pub ring: Vec<DVec2>,
}
pub fn triangulate(
    id: ObjectId,
    outer: &[Geodetic],
    holes: &[Vec<Geodetic>],
) -> Result<PolygonMesh> {
    let chart = Chart::from_points(outer)?;
    let outer: Vec<_> = outer
        .iter()
        .map(|&p| chart.project(p))
        .collect::<Result<_>>()?;
    validate_ring(&outer)?;
    let holes: Vec<Vec<_>> = holes
        .iter()
        .map(|h| h.iter().map(|&p| chart.project(p)).collect())
        .collect::<Result<_>>()?;
    for (i, hole) in holes.iter().enumerate() {
        validate_ring(hole)?;
        if location(hole[0], &outer) != 1 || rings_intersect(hole, &outer) {
            return Err(Error::InvalidGeometry(
                "hole must be strictly inside exterior",
            ));
        }
        for previous in &holes[..i] {
            if rings_intersect(previous, hole)
                || location(hole[0], previous) >= 0
                || location(previous[0], hole) >= 0
            {
                return Err(Error::InvalidGeometry("overlapping or nested holes"));
            }
        }
    }
    let area = signed_area(&outer).abs() - holes.iter().map(|h| signed_area(h).abs()).sum::<f64>();
    if area <= 0.0 {
        return Err(Error::InvalidGeometry("nonpositive polygon area"));
    }
    let mut vertices = outer.clone();
    let mut starts = Vec::new();
    for hole in &holes {
        starts.push(vertices.len());
        vertices.extend(hole);
    }
    let coordinates: Vec<_> = vertices.iter().flat_map(|p| [p.x, p.y]).collect();
    let indices = earcutr::earcut(&coordinates, &starts, 2)
        .map_err(|_| Error::InvalidGeometry("triangulation failed"))?;
    if vertices.len() > u32::MAX as usize {
        return Err(Error::BudgetExceeded);
    }
    let mesh = PolygonMesh {
        id,
        chart,
        vertices,
        indices: indices.into_iter().map(|i| i as u32).collect(),
        area,
        outer,
        holes,
    };
    if (mesh.triangle_area() - area).abs() > area * 1e-8 {
        return Err(Error::InvalidGeometry("triangulation area mismatch"));
    }
    Ok(mesh)
}
/// WGS84 geodesic circle, vertices at evenly spaced clockwise bearings from north.
/// Vincenty's direct solution; radius is in (0, 10,000,000] metres.
pub fn circle(center: Geodetic, radius: f64, segments: usize) -> Result<Vec<Geodetic>> {
    if !radius.is_finite()
        || !(0.0..=10_000_000.0).contains(&radius)
        || radius == 0.0
        || !(3..=65536).contains(&segments)
    {
        return Err(Error::InvalidGeometry("invalid geodesic circle"));
    }
    let phi = center.latitude().to_radians();
    let u = ((1.0 - FLATTENING) * phi.tan()).atan();
    let (su, cu) = u.sin_cos();
    let mut points = Vec::with_capacity(segments);
    for index in 0..segments {
        let bearing = std::f64::consts::TAU * index as f64 / segments as f64;
        let (sa, ca) = bearing.sin_cos();
        let sigma1 = u.tan().atan2(ca);
        let sin_alpha = cu * sa;
        let cos2_alpha = 1.0 - sin_alpha * sin_alpha;
        let u2 = cos2_alpha * (SEMI_MAJOR * SEMI_MAJOR - SEMI_MINOR * SEMI_MINOR)
            / (SEMI_MINOR * SEMI_MINOR);
        let a = 1.0 + u2 / 16384.0 * (4096.0 + u2 * (-768.0 + u2 * (320.0 - 175.0 * u2)));
        let b = u2 / 1024.0 * (256.0 + u2 * (-128.0 + u2 * (74.0 - 47.0 * u2)));
        let mut sigma = radius / (SEMI_MINOR * a);
        for _ in 0..16 {
            let (ss, cs) = sigma.sin_cos();
            let c2m = (2.0 * sigma1 + sigma).cos();
            let delta = b
                * ss
                * (c2m
                    + b / 4.0
                        * (cs * (-1.0 + 2.0 * c2m * c2m)
                            - b / 6.0 * c2m * (-3.0 + 4.0 * ss * ss) * (-3.0 + 4.0 * c2m * c2m)));
            let next = radius / (SEMI_MINOR * a) + delta;
            if (next - sigma).abs() < 1e-14 {
                sigma = next;
                break;
            }
            sigma = next;
        }
        let (ss, cs) = sigma.sin_cos();
        let c2m = (2.0 * sigma1 + sigma).cos();
        let temp = su * ss - cu * cs * ca;
        let lat = (su * cs + cu * ss * ca)
            .atan2((1.0 - FLATTENING) * (sin_alpha * sin_alpha + temp * temp).sqrt());
        let lambda = (ss * sa).atan2(cu * cs - su * ss * ca);
        let c = FLATTENING / 16.0 * cos2_alpha * (4.0 + FLATTENING * (4.0 - 3.0 * cos2_alpha));
        let lon = lambda
            - (1.0 - c)
                * FLATTENING
                * sin_alpha
                * (sigma + c * ss * (c2m + c * cs * (-1.0 + 2.0 * c2m * c2m)));
        points.push(Geodetic::new(
            center.longitude() + lon.to_degrees(),
            lat.to_degrees(),
            center.height(),
        )?);
    }
    Ok(points)
}
