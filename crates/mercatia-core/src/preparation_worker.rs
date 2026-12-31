//! Bounded background preparation of immutable render snapshots.
use crate::{
    camera::Camera,
    draping::TileSurface,
    error::{Error, Result},
    lod::{Detail, Field, standard_detail},
    prepared::{BatchId, PreparedScene},
    scene::Scene,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Request {
    scene: Scene,
    camera: Camera,
    surface_revision: u64,
    detail: Option<Detail>,
    moving: bool,
    cancelled: Arc<AtomicBool>,
}

impl Request {
    fn matches(&self, scene: &Scene, camera: &Camera, view: View) -> bool {
        self.compatible(scene, view)
            && self.camera == *camera
            && (self.detail.is_none()
                || (self.scene.selected(), self.scene.hovered())
                    == (scene.selected(), scene.hovered()))
    }

    fn compatible(&self, scene: &Scene, view: View) -> bool {
        self.surface_revision == view.surface_revision
            && self.scene.same_objects(scene)
            && self.detail == view.detail
            && self.moving == view.moving
    }
}

#[derive(Clone, Copy)]
pub(crate) struct View {
    pub(crate) surface_revision: u64,
    pub(crate) settled: bool,
    pub(crate) detail: Option<Detail>,
    pub(crate) moving: bool,
}

pub(crate) struct PreparationWorker {
    requests: Option<SyncSender<(Request, Arc<TileSurface>)>>,
    results: Receiver<(Result<PreparedScene>, Duration)>,
    in_flight: Option<Request>,
    completed: Option<Request>,
    completed_ok: bool,
    thread: Option<std::thread::JoinHandle<()>>,
    timing: PreparationTiming,
}

/// Cumulative observations of the background object preparation for one globe.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PreparationTiming {
    /// Jobs started successfully by the globe.
    pub submitted: u64,
    /// Job results received by the globe, including failed and discarded work.
    pub completed: u64,
    /// Received results that could not be published because the view changed.
    pub discarded: u64,
    /// Time spent preparing the received results, excluding the main-thread poll interval.
    pub worker_time: Duration,
}

impl PreparationWorker {
    pub(crate) fn new() -> Result<Self> {
        let (requests, jobs) = mpsc::sync_channel::<(Request, Arc<TileSurface>)>(1);
        let (done, results) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("mercatia-objects".into())
            .spawn(move || {
                let mut prepared = PreparedScene::default();
                while let Ok((job, surface)) = jobs.recv() {
                    let start = Instant::now();
                    let result = prepare(&mut prepared, &job, &surface).map(|()| prepared.clone());
                    if done.send((result, start.elapsed())).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| Error::InvalidData(format!("cannot spawn object worker: {error}")))?;
        Ok(Self {
            requests: Some(requests),
            results,
            in_flight: None,
            completed: None,
            completed_ok: false,
            thread: Some(thread),
            timing: PreparationTiming::default(),
        })
    }

    pub(crate) fn update(
        &mut self,
        scene: &Scene,
        camera: &Camera,
        surface: &Arc<TileSurface>,
        view: View,
        published: &mut PreparedScene,
    ) -> Result<Vec<BatchId>> {
        let mut changed = Vec::new();
        let ready = view.settled || (view.moving && !surface.tiles().is_empty());
        if self.in_flight.is_some() {
            match self.results.try_recv() {
                Ok((result, worker_time)) => {
                    let request = self.in_flight.take().ok_or(Error::StaleGeneration)?;
                    self.timing.completed = self.timing.completed.saturating_add(1);
                    self.timing.worker_time = self.timing.worker_time.saturating_add(worker_time);
                    if ready
                        && (request.matches(scene, camera, view)
                            || view.moving && request.compatible(scene, view))
                    {
                        match result {
                            Ok(next) => {
                                self.completed = Some(request);
                                self.completed_ok = true;
                                changed = next.changes_from(published);
                                *published = next;
                            }
                            Err(error)
                                if !matches!(error, Error::StaleGeneration)
                                    && request.matches(scene, camera, view) =>
                            {
                                self.completed = Some(request);
                                self.completed_ok = false;
                                return Err(error);
                            }
                            Err(_) => {
                                self.timing.discarded = self.timing.discarded.saturating_add(1);
                            }
                        }
                    } else {
                        self.timing.discarded = self.timing.discarded.saturating_add(1);
                    }
                }
                Err(TryRecvError::Empty) => {
                    if let Some(request) = &self.in_flight
                        && request.detail.is_some_and(Detail::projected)
                        && !(request.matches(scene, camera, view)
                            || view.moving && request.compatible(scene, view))
                    {
                        request.cancelled.store(true, Ordering::Relaxed);
                    }
                    return Ok(changed);
                }
                Err(TryRecvError::Disconnected) => {
                    return Err(Error::InvalidData("object worker stopped".into()));
                }
            }
        }
        if ready
            && !self
                .completed
                .as_ref()
                .is_some_and(|job| job.matches(scene, camera, view))
        {
            let job = Request {
                scene: scene.clone(),
                camera: camera.clone(),
                surface_revision: view.surface_revision,
                detail: view.detail,
                moving: view.moving,
                cancelled: Arc::new(AtomicBool::new(false)),
            };
            self.requests
                .as_ref()
                .ok_or(Error::StaleGeneration)?
                .try_send((job.clone(), surface.clone()))
                .map_err(|error| {
                    Error::InvalidData(format!("cannot queue object preparation: {error}"))
                })?;
            self.in_flight = Some(job);
            self.timing.submitted = self.timing.submitted.saturating_add(1);
        }
        Ok(changed)
    }

    pub(crate) fn timing(&self) -> PreparationTiming {
        self.timing
    }

    pub(crate) fn current(&self, scene: &Scene, camera: &Camera, view: View) -> bool {
        view.settled
            && self.completed_ok
            && self
                .completed
                .as_ref()
                .is_some_and(|job| job.matches(scene, camera, view))
            && self.in_flight.is_none()
    }
}

impl Drop for PreparationWorker {
    fn drop(&mut self) {
        self.requests.take();
        // One job at a time and room for one result, so the final send cannot block.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn prepare(prepared: &mut PreparedScene, job: &Request, surface: &TileSurface) -> Result<()> {
    let field = Field::new(&job.camera);
    if let Some(detail) = job.detail {
        prepared.update_detail(
            &job.scene,
            &field,
            surface,
            job.surface_revision,
            detail,
            || job.cancelled.load(Ordering::Relaxed),
        )?;
        return Ok(());
    }
    let visible = job.scene.subset(|object| field.intersects(object));
    let detail = standard_detail(&job.camera);
    prepared.update_with_line_width(
        &visible,
        surface,
        job.surface_revision,
        detail.options(false),
        detail.line_width(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::{Projection, Viewport},
        geodesy::Geodetic,
        scene::{Geometry, LayerId, ObjectId},
        tiles::{Coverage, Kind, Tile, TileData, TileKey},
    };
    use std::time::{Duration, Instant};

    #[test]
    fn publishes_only_current_batches_after_a_superseded_job() {
        let key = TileKey::new("test", "1", Kind::Height, 0, 1, 0).unwrap();
        let surface = Arc::new(TileSurface::new(vec![Arc::new(Tile {
            bounds: key.bounds().unwrap(),
            key,
            width: 2,
            height: 2,
            data: TileData::Height(vec![0.0; 4]),
            coverage: Coverage::Exact,
            warnings: vec![],
        })]));
        let target = Geodetic::new(1.0, 1.0, 0.0).unwrap();
        let mut camera = Camera::new(
            target,
            300.0,
            0.0,
            0.0,
            Viewport::new(1280, 720).unwrap(),
            Projection::new(45.0, 0.1, 1_000_000.0).unwrap(),
        )
        .unwrap();
        let mut scene = Scene::default();
        scene.add_layer(LayerId(0)).unwrap();
        scene
            .insert(ObjectId(1), LayerId(0), Geometry::Point(target))
            .unwrap();
        let mut worker = PreparationWorker::new().unwrap();
        let mut visible = PreparedScene::default();
        let view = View {
            surface_revision: 1,
            settled: true,
            detail: None,
            moving: false,
        };
        assert!(
            worker
                .update(&scene, &camera, &surface, view, &mut visible)
                .unwrap()
                .is_empty()
        );
        assert_eq!(visible.batches().count(), 0);

        let mut replacement = Scene::default();
        replacement.add_layer(LayerId(0)).unwrap();
        replacement
            .insert(ObjectId(2), LayerId(0), Geometry::Point(target))
            .unwrap();
        replacement.select(Some(ObjectId(2))).unwrap();
        camera.navigate(0.0, 0.0, 0.9, 0.0).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let changed = worker
                .update(&replacement, &camera, &surface, view, &mut visible)
                .unwrap();
            if !changed.is_empty() {
                assert!(changed.iter().all(|id| visible.batch(id).is_some()));
                break;
            }
            assert_eq!(visible.batches().count(), 0);
            assert!(Instant::now() < deadline, "preparation did not complete");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            visible
                .batches()
                .all(|batch| batch.object_ids == [ObjectId(2)])
        );
        assert_eq!(replacement.selected(), Some(ObjectId(2)));
        assert_eq!(worker.timing().submitted, 2);
        assert_eq!(worker.timing().completed, 2);
        assert_eq!(worker.timing().discarded, 1);
        assert!(
            worker
                .update(&replacement, &camera, &surface, view, &mut visible)
                .unwrap()
                .is_empty()
        );
        let uploaded: Vec<_> = visible.batches().map(|batch| batch.id).collect();
        let empty = Scene::default();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let changed = worker
                .update(&empty, &camera, &surface, view, &mut visible)
                .unwrap();
            if !changed.is_empty() {
                assert_eq!(changed, uploaded);
                assert_eq!(visible.batches().count(), 0);
                break;
            }
            assert!(
                Instant::now() < deadline,
                "batch removals were not published"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
