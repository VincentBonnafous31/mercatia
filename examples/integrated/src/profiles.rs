//! Versioned synthetic workload recipes for the three S5 navigation profiles.
use mercatia_core::{
    camera::{Camera, Projection, Viewport},
    error::{Error, Result},
    geodesy::Geodetic,
    scene::{Geometry, LayerId, ObjectId, Scene},
};
use serde::Serialize;
use std::{f64::consts::TAU, str::FromStr};

const ZONES: u64 = 5_000;
const QUADS: u64 = 50_000;
pub const VIEWPORT: [u32; 2] = [1920, 1080];
const WITNESS_LAYER: LayerId = LayerId(3);
const EDIT_ID: u64 = ZONES;
const SEAM_ID: u64 = ZONES - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Scenario {
    A,
    B,
    C,
}

impl FromStr for Scenario {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "A" => Ok(Self::A),
            "B" => Ok(Self::B),
            "C" => Ok(Self::C),
            _ => Err(Error::InvalidData("expected scenario A, B or C".into())),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Pose {
    /// Camera target in WGS84 longitude and latitude degrees.
    pub target: [f64; 2],
    pub distance_m: f64,
    pub heading_deg: f64,
    pub tilt_deg: f64,
}

impl Pose {
    /// Camera centered on the analytic terrain used by the local tile generator.
    pub fn camera(self, viewport: Viewport) -> Result<Camera> {
        let [lon, lat] = self.target;
        Camera::new(
            Geodetic::new(lon, lat, crate::generate::elevation(lon, lat))?,
            self.distance_m,
            self.heading_deg,
            self.tilt_deg,
            viewport,
            Projection::new(45.0, 0.1, 100_000_000.0)?,
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Waypoint {
    at_ms: u32,
    pose: Pose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Hover,
    Click,
}

#[derive(Debug, Clone, Copy, Serialize, serde::Deserialize)]
pub struct Interaction {
    /// Milliseconds since navigation began.
    pub at_ms: u32,
    pub action: Action,
    /// Pixel position in the physical globe viewport.
    pub pixel: [u32; 2],
    pub expected_id: u64,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Witness {
    id: u64,
    center: [f64; 2],
    radius_deg: f64,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Edit {
    pub id: u64,
    /// Old and new reference centers in WGS84 degrees.
    pub before: [f64; 2],
    pub after: [f64; 2],
}

#[derive(Serialize)]
pub struct Profile {
    generator_version: u32,
    scenario: Scenario,
    seed: u64,
    source_zones: u64,
    source_quads: u64,
    source_vertices: u64,
    physical_viewport: [u32; 2],
    waypoints: Vec<Waypoint>,
    interactions: Vec<Interaction>,
    witnesses: Vec<Witness>,
    edit: Edit,
}

impl Profile {
    /// Fix the geometry recipe and all input expectations before a passage runs.
    pub fn new(scenario: Scenario, seed: u64) -> Self {
        let waypoints = route(scenario);
        let mut witnesses = Vec::<Witness>::new();
        let mut interactions = Vec::with_capacity(90);
        let edit_time_ms = 58_750;
        let mut next_quad = ZONES + QUADS;
        for second in 0..60 {
            let events = [(250, Action::Hover), (750, Action::Click)];
            for (offset, action) in events.into_iter().take(1 + usize::from(second % 2 == 0)) {
                let at_ms = second * 1000 + offset;
                let pose = interpolate(&waypoints, at_ms);
                let on_seam = scenario == Scenario::C
                    && longitude(pose.target[0] - 180.0).hypot(pose.target[1] - 10.0) < 0.24;
                let center = if on_seam { [-180.0, 10.0] } else { pose.target };
                let expected_id = match witnesses.iter().find(|witness| witness.center == center) {
                    Some(witness) => witness.id,
                    None => {
                        let id = if on_seam {
                            SEAM_ID
                        } else if at_ms == edit_time_ms {
                            EDIT_ID
                        } else {
                            let id = next_quad;
                            next_quad -= 1;
                            id
                        };
                        let radius_deg = if on_seam {
                            0.24
                        } else {
                            (pose.distance_m / 14_000_000.0).clamp(0.012, 2.0)
                        };
                        witnesses.push(Witness {
                            id,
                            center,
                            radius_deg,
                        });
                        id
                    }
                };
                interactions.push(Interaction {
                    at_ms,
                    action,
                    pixel: [VIEWPORT[0] / 2, VIEWPORT[1] / 2],
                    expected_id,
                });
            }
        }
        for index in 0..witnesses.len() {
            if witnesses[index].id == SEAM_ID {
                continue;
            }
            let center = witnesses[index].center;
            let separation = witnesses
                .iter()
                .filter(|witness| witness.center != center)
                .map(|witness| {
                    longitude(witness.center[0] - center[0])
                        .abs()
                        .max((witness.center[1] - center[1]).abs())
                })
                .fold(f64::INFINITY, f64::min);
            witnesses[index].radius_deg = witnesses[index].radius_deg.min(separation * 0.45);
        }
        let before = interpolate(&waypoints, edit_time_ms).target;
        let edit = Edit {
            id: EDIT_ID,
            before,
            after: [before[0], before[1] + 0.25],
        };
        Self {
            generator_version: 1,
            scenario,
            seed,
            source_zones: ZONES,
            source_quads: QUADS,
            source_vertices: ZONES * 160 + QUADS * 4,
            physical_viewport: VIEWPORT,
            waypoints,
            interactions,
            witnesses,
            edit,
        }
    }

    pub fn camera_at(&self, at_ms: u32) -> Pose {
        interpolate(&self.waypoints, at_ms)
    }

    pub fn interactions(&self) -> &[Interaction] {
        &self.interactions
    }

    pub fn edit(&self) -> Edit {
        self.edit
    }

    /// Source counts and reference centers used by the campaign independently
    /// of the adaptive renderer. Zone centers precede quadrilateral centers.
    pub fn reference_centers(&self) -> Result<Vec<Geodetic>> {
        (1..=ZONES + QUADS)
            .map(|id| {
                let [lon, lat] = distribution(self.scenario, self.seed, id);
                let [lon, lat] = self
                    .witnesses
                    .iter()
                    .find(|witness| witness.id == id)
                    .map_or([lon, lat], |witness| witness.center);
                Geodetic::new(lon, lat, crate::generate::elevation(lon, lat))
            })
            .collect()
    }

    pub fn edit_geometry(&self) -> Result<Geometry> {
        let witness = self
            .witnesses
            .iter()
            .find(|witness| witness.id == self.edit.id)
            .ok_or_else(|| Error::InvalidData("missing edit witness".into()))?;
        polygon(self.edit.after, witness.radius_deg, 160, false)
    }

    pub fn manifest(&self) -> Result<Vec<u8>> {
        serde_json::to_vec_pretty(self).map_err(|error| Error::InvalidData(error.to_string()))
    }

    /// Reference center before editing. IDs are one-based; zones precede quads.
    pub fn center(&self, id: ObjectId) -> Option<[f64; 2]> {
        if !(1..=ZONES + QUADS).contains(&id.0) {
            return None;
        }
        Some(
            self.witnesses
                .iter()
                .find(|witness| witness.id == id.0)
                .map_or_else(
                    || distribution(self.scenario, self.seed, id.0),
                    |witness| witness.center,
                ),
        )
    }

    /// Expand the recipe into a fresh source scene for one passage.
    pub fn scene(&self) -> Result<Scene> {
        let mut scene = Scene::default();
        for layer in [LayerId(1), LayerId(2), WITNESS_LAYER] {
            scene.add_layer(layer)?;
        }
        for id in 1..=ZONES + QUADS {
            let zone = id <= ZONES;
            let count = if zone { 160 } else { 4 };
            let (center, radius, layer, lobed) =
                if let Some(witness) = self.witnesses.iter().find(|witness| witness.id == id) {
                    (witness.center, witness.radius_deg, WITNESS_LAYER, false)
                } else {
                    let radius = match (self.scenario, zone) {
                        (Scenario::A, true) => 0.008,
                        (Scenario::A, false) => 0.003,
                        (_, true) => 0.28,
                        (_, false) => 0.09,
                    };
                    (
                        distribution(self.scenario, self.seed, id),
                        radius,
                        LayerId(1 + u64::from(zone)),
                        zone && id % 2 == 0,
                    )
                };
            scene.insert(ObjectId(id), layer, polygon(center, radius, count, lobed)?)?;
        }
        Ok(scene)
    }
}

fn route(scenario: Scenario) -> Vec<Waypoint> {
    let rows: &[(u32, f64, f64, f64, f64, f64)] = match scenario {
        Scenario::B => &[
            (0, -85.0, 20.0, 19e6, 0.0, 0.0),
            (15_000, -10.0, 39.0, 19e6, 0.0, 0.0),
            (29_000, 6.0, 45.0, 300e3, 10.0, 15.0),
            (30_000, 6.0, 45.0, 300e3, 10.0, 15.0),
            (35_000, 6.0, 45.0, 19e6, 0.0, 0.0),
            (41_000, -101.0, 38.0, 19e6, 0.0, 0.0),
            (45_000, -104.0, 40.0, 300e3, 15.0, 15.0),
            (50_000, -104.0, 40.0, 19e6, 0.0, 0.0),
            (55_000, 5.2, 44.5, 19e6, 0.0, 0.0),
            (59_000, 6.0, 45.0, 300e3, 10.0, 15.0),
            (60_000, 6.0, 45.0, 300e3, 10.0, 15.0),
        ],
        Scenario::A => &[
            (0, 5.85, 44.91, 360e3, 0.0, 0.0),
            (15_000, 6.15, 44.95, 300e3, 35.0, 20.0),
            (30_000, 6.17, 45.10, 340e3, 70.0, 25.0),
            (45_000, 5.88, 45.14, 310e3, 100.0, 15.0),
            (60_000, 5.92, 45.01, 360e3, 130.0, 5.0),
        ],
        Scenario::C => &[
            (0, 179.86, 10.0, 285e3, 0.0, 0.0),
            (3_000, 180.14, 10.0, 285e3, 5.0, 0.0),
            (15_000, 186.0, 10.45, 600e3, 10.0, 15.0),
            (30_000, 192.0, 10.9, 900e3, 20.0, 20.0),
            (44_000, 180.14, 10.0, 400e3, 10.0, 10.0),
            (48_000, 179.86, 10.0, 400e3, 5.0, 5.0),
            (60_000, 175.0, 9.6, 300e3, 0.0, 0.0),
        ],
    };
    rows.iter()
        .map(
            |&(at_ms, lon, lat, distance_m, heading_deg, tilt_deg)| Waypoint {
                at_ms,
                pose: Pose {
                    target: [lon, lat],
                    distance_m,
                    heading_deg,
                    tilt_deg,
                },
            },
        )
        .collect()
}

fn interpolate(path: &[Waypoint], at_ms: u32) -> Pose {
    let at_ms = at_ms.min(60_000);
    let segment = path
        .windows(2)
        .find(|segment| at_ms <= segment[1].at_ms)
        .unwrap_or(&path[path.len() - 2..]);
    let (a, b) = (segment[0], segment[1]);
    let t = f64::from(at_ms - a.at_ms) / f64::from(b.at_ms - a.at_ms);
    let lerp = |x, y| x + (y - x) * t;
    Pose {
        target: [
            longitude(lerp(a.pose.target[0], b.pose.target[0])),
            lerp(a.pose.target[1], b.pose.target[1]),
        ],
        distance_m: lerp(a.pose.distance_m.ln(), b.pose.distance_m.ln()).exp(),
        heading_deg: lerp(a.pose.heading_deg, b.pose.heading_deg),
        tilt_deg: lerp(a.pose.tilt_deg, b.pose.tilt_deg),
    }
}

fn longitude(value: f64) -> f64 {
    (value + 180.0).rem_euclid(360.0) - 180.0
}

fn distribution(scenario: Scenario, seed: u64, id: u64) -> [f64; 2] {
    let u = fraction(seed ^ id.wrapping_mul(2));
    let v = fraction(seed ^ id.wrapping_mul(2).wrapping_add(1));
    match scenario {
        Scenario::A => [6.0 + u - 0.5, 45.0 + 0.8 * (v - 0.5)],
        Scenario::B => [360.0 * u - 180.0, (1.96 * v - 0.98).asin().to_degrees()],
        Scenario::C => {
            let band = id % 3;
            let lon = 180.0 + 70.0 * (u - 0.5) + 60.0 * band as f64;
            let lat = 10.0 + 9.0 * band as f64 + (lon - 180.0).to_radians().sin() * 5.0;
            [longitude(lon), lat + 0.8 * (v - 0.5)]
        }
    }
}

fn fraction(mut value: u64) -> f64 {
    value = value.wrapping_add(0x9e3779b97f4a7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((value ^ (value >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

fn polygon(center: [f64; 2], radius: f64, count: u32, lobed: bool) -> Result<Geometry> {
    let outer = (0..count)
        .map(|index| {
            let angle = TAU * f64::from(index) / f64::from(count);
            let radius = if lobed {
                radius * (1.0 + 0.12 * (5.0 * angle).cos())
            } else {
                radius
            };
            Geodetic::new(
                longitude(center[0] + radius * angle.cos()),
                center[1] + radius * angle.sin(),
                0.0,
            )
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Geometry::Polygon {
        outer,
        holes: Vec::new(),
    })
}
