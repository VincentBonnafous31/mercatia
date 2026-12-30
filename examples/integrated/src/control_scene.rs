//! US2 synthetic control objects. Coordinates do not describe operational assets.
use mercatia_core::{
    error::Result,
    geodesy::Geodetic,
    geometry::circle,
    scene_io::{GeometryDocument, ObjectDocument, SceneDocument, write_scene},
};
use std::path::Path;
fn rectangle(w: f64, s: f64, e: f64, n: f64) -> Vec<[f64; 3]> {
    vec![[w, s, 0.0], [e, s, 0.0], [e, n, 0.0], [w, n, 0.0]]
}
pub fn document() -> Result<SceneDocument> {
    let center = Geodetic::new(6.035, 45.0, 0.0)?;
    let ring = circle(center, 800.0, 64)?
        .into_iter()
        .map(|p| [p.longitude(), p.latitude(), 0.0])
        .collect();
    Ok(SceneDocument {
        schema_version: 1,
        layers: vec![0, 1],
        objects: vec![
            ObjectDocument {
                id: 1,
                layer: 1,
                geometry: GeometryDocument::Point {
                    position: [5.975, 45.005, 0.0],
                },
            },
            ObjectDocument {
                id: 2,
                layer: 1,
                geometry: GeometryDocument::Line {
                    points: vec![[5.96, 44.99, 0.0], [6.0, 45.015, 0.0], [6.04, 44.99, 0.0]],
                },
            },
            ObjectDocument {
                id: 3,
                layer: 0,
                geometry: GeometryDocument::Polygon {
                    outer: rectangle(5.985, 44.99, 6.015, 45.01),
                    holes: vec![rectangle(5.995, 44.996, 6.005, 45.004)],
                },
            },
            ObjectDocument {
                id: 4,
                layer: 0,
                geometry: GeometryDocument::Polygon {
                    outer: ring,
                    holes: vec![],
                },
            },
            ObjectDocument {
                id: 5,
                layer: 0,
                geometry: GeometryDocument::Polygon {
                    outer: rectangle(5.96, 44.975, 5.975, 44.985),
                    holes: vec![],
                },
            },
            ObjectDocument {
                id: 6,
                layer: 0,
                geometry: GeometryDocument::Polygon {
                    outer: rectangle(179.9, 9.95, -179.9, 10.05),
                    holes: vec![rectangle(179.97, 9.98, -179.97, 10.02)],
                },
            },
            ObjectDocument {
                id: 7,
                layer: 1,
                geometry: GeometryDocument::Line {
                    points: vec![[179.8, 10.08, 0.0], [-179.8, 10.08, 0.0]],
                },
            },
            ObjectDocument {
                id: 8,
                layer: 0,
                geometry: GeometryDocument::Polygon {
                    outer: vec![
                        [-135.0, 89.0, 0.0],
                        [-45.0, 89.0, 0.0],
                        [45.0, 89.0, 0.0],
                        [135.0, 89.0, 0.0],
                    ],
                    holes: vec![],
                },
            },
        ],
    })
}
pub fn write(root: &Path) -> Result<()> {
    write_scene(&root.join("control-scene.json"), &document()?)
}
