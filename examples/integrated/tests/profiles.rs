use mercatia_core::{
    camera::Viewport,
    draping::Surface,
    error::Result,
    geodesy::Geodetic,
    picking::PickIndex,
    scene::{Geometry, ObjectId},
};
use mercatia_demo::profiles::{Action, Pose, Profile, Scenario};

struct AnalyticTerrain;

impl Surface for AnalyticTerrain {
    fn height(&self, point: Geodetic) -> Result<f64> {
        Ok(mercatia_demo::generate::elevation(
            point.longitude(),
            point.latitude(),
        ))
    }

    fn height_bounds(&self) -> (f64, f64) {
        (-500.0, 4_700.0)
    }

    fn slope_bound(&self) -> Option<f64> {
        Some(0.1)
    }
}

#[test]
fn each_profile_has_the_prescribed_source_load() {
    for scenario in [Scenario::B, Scenario::A, Scenario::C] {
        let profile = Profile::new(scenario, 1);
        let scene = profile.scene().unwrap();
        let mut counts = [0; 2];
        let mut vertices = 0;
        for object in scene.objects() {
            let Geometry::Polygon { outer, holes } = object.geometry() else {
                panic!("unexpected source geometry");
            };
            assert!(holes.is_empty());
            assert_ne!(outer.first(), outer.last());
            counts[match outer.len() {
                160 => 0,
                4 => 1,
                size => panic!("unexpected ring size {size}"),
            }] += 1;
            vertices += outer.len();
        }
        assert_eq!(counts, [5_000, 50_000]);
        assert_eq!(vertices, 1_000_000);
    }
}

#[test]
fn profiles_freeze_camera_actions_and_expected_ids() {
    let viewport = Viewport::new(1920, 1080).unwrap();
    for scenario in [Scenario::B, Scenario::A, Scenario::C] {
        let profile = Profile::new(scenario, 7);
        let scene = profile.scene().unwrap();
        let interactions = profile.interactions();
        assert_eq!(
            interactions
                .iter()
                .filter(|event| event.action == Action::Hover)
                .count(),
            60
        );
        assert_eq!(
            interactions
                .iter()
                .filter(|event| event.action == Action::Click)
                .count(),
            30
        );
        assert!(
            interactions
                .windows(2)
                .all(|pair| pair[0].at_ms < pair[1].at_ms)
        );
        let mut index = PickIndex::default();
        let witnesses = scene.subset(|object| object.layer() == *scene.layers().last().unwrap());
        index.synchronize(&witnesses).unwrap();
        for event in interactions {
            assert!(event.at_ms < 60_000);
            assert_eq!(event.pixel, [960, 540]);
            assert!(scene.object(ObjectId(event.expected_id)).is_some());
            let camera = profile.camera_at(event.at_ms).camera(viewport).unwrap();
            let result = index
                .pick(
                    &witnesses,
                    camera.generation(),
                    camera.ray(event.pixel.map(f64::from)).unwrap(),
                    &AnalyticTerrain,
                    0.1,
                )
                .unwrap();
            assert_eq!(
                result.object,
                Some(ObjectId(event.expected_id)),
                "{scenario:?} at {}",
                event.at_ms
            );
        }
        let change = profile.edit();
        let mut changed = witnesses.clone();
        let id = ObjectId(change.id);
        assert_eq!(profile.center(id), Some(change.before));
        assert_eq!(scene.object(id).unwrap().geometry().vertex_count(), 160);
        assert_eq!(
            interactions
                .iter()
                .find(|event| event.at_ms == 58_750)
                .unwrap()
                .expected_id,
            change.id
        );
        changed.select(Some(id)).unwrap();
        changed
            .replace(id, profile.edit_geometry().unwrap())
            .unwrap();
        assert_eq!(changed.selected(), Some(id));
        assert_ne!(change.before, change.after);
        assert_eq!(changed.objects().count(), witnesses.objects().count());
        let neighbor = witnesses
            .objects()
            .find(|object| object.id() != id)
            .unwrap();
        assert_eq!(
            changed.object(neighbor.id()).unwrap().revision(),
            neighbor.revision()
        );
        index.synchronize(&changed).unwrap();
        for (target, expected) in [(change.before, None), (change.after, Some(id))] {
            let camera = Pose {
                target,
                ..profile.camera_at(60_000)
            }
            .camera(viewport)
            .unwrap();
            let result = index
                .pick(
                    &changed,
                    camera.generation(),
                    camera.ray([960.0, 540.0]).unwrap(),
                    &AnalyticTerrain,
                    0.1,
                )
                .unwrap();
            assert_eq!(result.object, expected, "{scenario:?} at {target:?}");
        }
    }
}

#[test]
fn generation_is_seeded_and_corridor_witness_crosses_the_seam() {
    let profile = Profile::new(Scenario::C, 13);
    let same = Profile::new(Scenario::C, 13);
    let other = Profile::new(Scenario::C, 14);
    assert_eq!(profile.manifest().unwrap(), same.manifest().unwrap());
    assert_ne!(profile.center(ObjectId(1)), other.center(ObjectId(1)));
    let visits = profile
        .interactions()
        .iter()
        .filter(|event| event.expected_id == profile.interactions()[0].expected_id)
        .map(|event| profile.camera_at(event.at_ms).target[0])
        .collect::<Vec<_>>();
    assert!(visits.iter().any(|lon| *lon > 179.0));
    assert!(visits.iter().any(|lon| *lon < -179.0));
    assert!(
        visits
            .windows(2)
            .filter(|pair| (pair[0] - pair[1]).abs() > 350.0)
            .count()
            >= 2
    );

    let world = Profile::new(Scenario::B, 13);
    let mut sectors = [[false; 12]; 2];
    for id in 1..=55_000 {
        let [lon, lat] = world.center(ObjectId(id)).unwrap();
        sectors[usize::from(lat >= 0.0)][((lon + 180.0) / 30.0) as usize] = true;
    }
    assert!(sectors.into_iter().flatten().all(|filled| filled));
    let expected_at = |at_ms| {
        world
            .interactions()
            .iter()
            .find(|event| event.at_ms == at_ms)
            .unwrap()
            .expected_id
    };
    assert_eq!(expected_at(29_250), expected_at(59_250));
    assert_ne!(expected_at(45_250), expected_at(59_250));
}

#[test]
fn regional_reference_centers_stay_in_view_at_sampled_times() {
    let profile = Profile::new(Scenario::A, 1);
    let points = (1..=55_000)
        .map(|id| {
            let [lon, lat] = profile.center(ObjectId(id)).unwrap();
            Geodetic::new(lon, lat, mercatia_demo::generate::elevation(lon, lat)).unwrap()
        })
        .collect::<Vec<_>>();
    for at_ms in (0..=60_000).step_by(500) {
        let camera = profile
            .camera_at(at_ms)
            .camera(Viewport::new(1920, 1080).unwrap())
            .unwrap();
        let visible = |point: &&Geodetic| {
            let ecef = point.to_ecef();
            (camera.eye() - ecef).dot(point.basis()[2]) > 0.0 && camera.project(ecef).is_some()
        };
        assert!(points[..5_000].iter().filter(visible).count() >= 4_000);
        assert!(points[5_000..].iter().filter(visible).count() >= 40_000);
    }
}
