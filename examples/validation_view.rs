//! Shared command-line controls for the two demonstration hosts.
use mercatia_core::{
    camera::Camera,
    error::{Error, Result},
    geodesy::Geodetic,
    globe::Globe,
    pick_result::PickResult,
};

pub(crate) struct Orbit([f64; 5]);

impl Orbit {
    pub(crate) fn parse(text: &str) -> Result<Self> {
        let invalid =
            || Error::InvalidData("expected --orbit lon,lat,distance,heading,tilt".into());
        let mut fields = text.split(',');
        let mut values = [0.0; 5];
        for value in &mut values {
            *value = fields
                .next()
                .ok_or_else(invalid)?
                .parse()
                .map_err(|_| invalid())?;
        }
        if fields.next().is_some() {
            return Err(invalid());
        }
        Ok(Self(values))
    }

    pub(crate) fn apply(&self, globe: &mut Globe) -> Result<()> {
        let [lon, lat, distance, heading, tilt] = self.0;
        let camera = Camera::new(
            Geodetic::new(lon, lat, 0.0)?,
            distance,
            heading,
            tilt,
            globe.camera.viewport(),
            globe.camera.projection(),
        )?;
        globe.camera.reset(&camera)
    }
}

pub(crate) fn trace_pick(pixel: [f64; 2], camera: &Camera, result: &PickResult) {
    let [x, y] = pixel;
    let [width, height] = camera.viewport().size();
    let object = result
        .object
        .map_or_else(|| "-".into(), |id| id.0.to_string());
    let coordinates = result.position.map_or_else(
        || "-,-,-".into(),
        |p| {
            format!(
                "{:.15},{:.15},{:.9}",
                p.longitude(),
                p.latitude(),
                p.height()
            )
        },
    );
    println!(
        "pick,{width},{height},{x:.6},{y:.6},{object},{:?},{coordinates}",
        result.coverage
    );
}
