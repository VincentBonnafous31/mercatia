//! Small versioned S5 scene documents, independent of both window systems.
use crate::{
    error::{Error, Result},
    geodesy::Geodetic,
    scene::{Geometry, LayerId, ObjectId, Scene},
};
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDocument {
    pub schema_version: u32,
    pub layers: Vec<u64>,
    pub objects: Vec<ObjectDocument>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectDocument {
    pub id: u64,
    pub layer: u64,
    pub geometry: GeometryDocument,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum GeometryDocument {
    Point {
        position: [f64; 3],
    },
    Line {
        points: Vec<[f64; 3]>,
    },
    Polygon {
        outer: Vec<[f64; 3]>,
        holes: Vec<Vec<[f64; 3]>>,
    },
}
fn points(values: Vec<[f64; 3]>) -> Result<Vec<Geodetic>> {
    values
        .into_iter()
        .map(|[lon, lat, h]| Geodetic::new(lon, lat, h))
        .collect()
}
pub fn parse_scene(bytes: &[u8]) -> Result<Scene> {
    let document: SceneDocument =
        serde_json::from_slice(bytes).map_err(|e| Error::InvalidData(e.to_string()))?;
    if document.schema_version != 1 {
        return Err(Error::InvalidData("unsupported scene schema".into()));
    }
    let mut scene = Scene::default();
    for layer in document.layers {
        scene.add_layer(LayerId(layer))?;
    }
    for object in document.objects {
        let geometry = match object.geometry {
            GeometryDocument::Point {
                position: [lon, lat, h],
            } => Geometry::Point(Geodetic::new(lon, lat, h)?),
            GeometryDocument::Line { points: values } => Geometry::Line(points(values)?),
            GeometryDocument::Polygon { outer, holes } => {
                let outer = points(outer)?;
                let holes = holes.into_iter().map(points).collect::<Result<Vec<_>>>()?;
                crate::geometry::triangulate(ObjectId(object.id), &outer, &holes)?;
                Geometry::Polygon { outer, holes }
            }
        };
        scene.insert(ObjectId(object.id), LayerId(object.layer), geometry)?;
    }
    Ok(scene)
}
pub fn read_scene(path: &Path) -> Result<Scene> {
    parse_scene(&crate::tiles::read_limited(path, 16 * 1024 * 1024)?)
}
pub fn write_scene(path: &Path, document: &SceneDocument) -> Result<()> {
    let bytes =
        serde_json::to_vec_pretty(document).map_err(|e| Error::InvalidData(e.to_string()))?;
    parse_scene(&bytes)?;
    std::fs::write(path, bytes).map_err(|e| crate::tiles::io_error(path, e))
}
