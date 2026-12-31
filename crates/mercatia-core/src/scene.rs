//! CPU scene with stable identities and transactional revisions.
use crate::{
    error::{Error, Result},
    geodesy::Geodetic,
};
use glam::DVec3;
use std::{collections::BTreeMap, sync::Arc};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerId(pub u64);
#[derive(Debug, Clone)]
pub enum Geometry {
    Point(Geodetic),
    Line(Vec<Geodetic>),
    /// Rings are implicitly closed; the final vertex must not repeat the first.
    Polygon {
        outer: Vec<Geodetic>,
        holes: Vec<Vec<Geodetic>>,
    },
}
impl Geometry {
    pub fn vertex_count(&self) -> usize {
        match self {
            Self::Point(_) => 1,
            Self::Line(v) => v.len(),
            Self::Polygon { outer, holes } => {
                outer.len() + holes.iter().map(Vec::len).sum::<usize>()
            }
        }
    }
    /// Structural validation; detailed topology is checked during preparation.
    pub fn validate(&self) -> Result<()> {
        fn ring(v: &[Geodetic]) -> Result<()> {
            if v.len() < 3 || v.first() == v.last() || v.windows(2).any(|p| p[0] == p[1]) {
                return Err(Error::InvalidGeometry(
                    "ring needs distinct vertices and implicit closure",
                ));
            }
            Ok(())
        }
        match self {
            Self::Point(_) => Ok(()),
            Self::Line(v) if v.len() >= 2 && v.windows(2).any(|p| p[0] != p[1]) => Ok(()),
            Self::Line(_) => Err(Error::InvalidGeometry("line needs two distinct positions")),
            Self::Polygon { outer, holes } => {
                ring(outer)?;
                for h in holes {
                    ring(h)?;
                }
                Ok(())
            }
        }
    }
}
#[derive(Debug, Clone)]
pub struct Object {
    id: ObjectId,
    layer: LayerId,
    geometry: Arc<Geometry>,
    revision: u64,
    bounds: ObjectBounds,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ObjectBounds {
    pub(crate) center: DVec3,
    pub(crate) radius: f64,
    pub(crate) surface_center: DVec3,
    pub(crate) normal: DVec3,
    pub(crate) longitude: f64,
    pub(crate) latitude: f64,
    pub(crate) angular_radius: f64,
}

impl ObjectBounds {
    fn new(geometry: &Geometry) -> Self {
        let points = match geometry {
            Geometry::Point(point) => std::slice::from_ref(point),
            Geometry::Line(points) => points,
            Geometry::Polygon { outer, .. } => outer,
        };
        let center =
            points.iter().map(|point| point.to_ecef()).sum::<DVec3>() / points.len() as f64;
        let radius = points
            .iter()
            .map(|point| point.to_ecef().distance(center))
            .fold(0.0_f64, f64::max);
        let reference = Geodetic::from_ecef(center).unwrap_or(points[0]);
        let surface_center = reference.with_height(0.0).unwrap_or(reference).to_ecef();
        Self {
            center,
            radius,
            surface_center,
            normal: reference.basis()[2],
            longitude: reference.longitude(),
            latitude: reference.latitude(),
            angular_radius: (2.0
                * (radius / (2.0 * crate::geodesy::SEMI_MINOR))
                    .min(1.0)
                    .asin())
            .to_degrees(),
        }
    }
}
impl Object {
    pub fn id(&self) -> ObjectId {
        self.id
    }
    pub fn layer(&self) -> LayerId {
        self.layer
    }
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }
    pub(crate) fn geometry_snapshot(&self) -> &Arc<Geometry> {
        &self.geometry
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn bounds(&self) -> ObjectBounds {
        self.bounds
    }
}
#[derive(Debug, Default, Clone)]
pub struct Scene {
    objects: Arc<BTreeMap<ObjectId, Object>>,
    layers: Vec<LayerId>,
    sources: Vec<String>,
    revision: u64,
    hovered: Option<ObjectId>,
    selected: Option<ObjectId>,
}
impl Scene {
    pub(crate) fn interaction_subset(&self) -> Self {
        Self {
            objects: Arc::new(
                [self.hovered, self.selected]
                    .into_iter()
                    .flatten()
                    .filter_map(|id| self.object(id).map(|object| (id, object.clone())))
                    .collect(),
            ),
            layers: self.layers.clone(),
            sources: Vec::new(),
            revision: self.revision,
            hovered: self.hovered,
            selected: self.selected,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// True when snapshots share the same immutable object map.
    /// This does not compare the hover and selection states.
    pub fn same_objects(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.objects, &other.objects)
    }
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.objects.values()
    }
    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id)
    }
    /// Last layer is foremost.
    pub fn layers(&self) -> &[LayerId] {
        &self.layers
    }
    pub fn sources(&self) -> &[String] {
        &self.sources
    }
    pub fn selected(&self) -> Option<ObjectId> {
        self.selected
    }
    pub fn hovered(&self) -> Option<ObjectId> {
        self.hovered
    }
    fn next_revision(&self) -> Result<u64> {
        self.revision
            .checked_add(1)
            .ok_or_else(|| Error::InvalidData("scene revision exhausted".into()))
    }
    pub fn add_layer(&mut self, layer: LayerId) -> Result<()> {
        if self.layers.contains(&layer) {
            return Err(Error::InvalidData("duplicate layer".into()));
        }
        let revision = self.next_revision()?;
        self.layers.push(layer);
        self.revision = revision;
        Ok(())
    }
    pub fn add_source(&mut self, source: String) -> Result<()> {
        if source.is_empty() || self.sources.contains(&source) {
            return Err(Error::InvalidData("empty or duplicate source".into()));
        }
        let revision = self.next_revision()?;
        self.sources.push(source);
        self.revision = revision;
        Ok(())
    }
    pub fn insert(&mut self, id: ObjectId, layer: LayerId, geometry: Geometry) -> Result<()> {
        if self.objects.contains_key(&id) {
            return Err(Error::DuplicateObject(id.0));
        }
        if !self.layers.contains(&layer) {
            return Err(Error::InvalidData("unknown layer".into()));
        }
        geometry.validate()?;
        let bounds = ObjectBounds::new(&geometry);
        let revision = self.next_revision()?;
        Arc::make_mut(&mut self.objects).insert(
            id,
            Object {
                id,
                layer,
                geometry: Arc::new(geometry),
                revision: 1,
                bounds,
            },
        );
        self.revision = revision;
        Ok(())
    }
    pub fn replace(&mut self, id: ObjectId, geometry: Geometry) -> Result<()> {
        geometry.validate()?;
        let bounds = ObjectBounds::new(&geometry);
        let revision = self.next_revision()?;
        let object_revision = self
            .objects
            .get(&id)
            .ok_or(Error::UnknownObject(id.0))?
            .revision
            .checked_add(1)
            .ok_or_else(|| Error::InvalidData("object revision exhausted".into()))?;
        let object = Arc::make_mut(&mut self.objects)
            .get_mut(&id)
            .ok_or(Error::UnknownObject(id.0))?;
        object.geometry = Arc::new(geometry);
        object.bounds = bounds;
        object.revision = object_revision;
        self.revision = revision;
        Ok(())
    }
    fn check_id(&self, id: Option<ObjectId>) -> Result<()> {
        if let Some(id) = id
            && !self.objects.contains_key(&id)
        {
            return Err(Error::UnknownObject(id.0));
        }
        Ok(())
    }
    pub fn select(&mut self, id: Option<ObjectId>) -> Result<()> {
        self.check_id(id)?;
        self.selected = id;
        Ok(())
    }
    pub fn hover(&mut self, id: Option<ObjectId>) -> Result<()> {
        self.check_id(id)?;
        self.hovered = id;
        Ok(())
    }
}

impl Scene {
    /// A render snapshot retaining source object revisions and interaction state.
    pub fn subset(&self, mut include: impl FnMut(&Object) -> bool) -> Self {
        Self {
            objects: Arc::new(
                self.objects
                    .iter()
                    .filter(|(_, object)| include(object))
                    .map(|(&id, object)| (id, object.clone()))
                    .collect(),
            ),
            layers: self.layers.clone(),
            sources: self.sources.clone(),
            revision: self.revision,
            hovered: self.hovered,
            selected: self.selected,
        }
    }
}
