//! Bounded background loading with generation cancellation.
use crate::{
    cache::TileCache,
    error::{Error, Result},
    tiles::{Coverage, LocalSource, Tile, TileKey},
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc::{self, Receiver, SyncSender, TryRecvError},
};
pub struct Loaded {
    pub generation: u64,
    pub requested: TileKey,
    pub result: Result<Arc<Tile>>,
}
pub struct Loader {
    requests: Option<SyncSender<(TileKey, u64)>>,
    results: Receiver<Loaded>,
    generation: Arc<AtomicU64>,
    worker: Option<std::thread::JoinHandle<()>>,
    in_flight: usize,
    capacity: usize,
}
impl Loader {
    /// One worker, at most capacity outstanding requests/results. Disk I/O stays off the UI thread.
    pub fn new(
        sources: Vec<LocalSource>,
        mut cache: Option<TileCache>,
        capacity: usize,
    ) -> Result<Self> {
        if capacity == 0 || capacity > 1024 {
            return Err(Error::InvalidData(
                "loader capacity outside 1..=1024".into(),
            ));
        }
        let (tx, rx) = mpsc::sync_channel::<(TileKey, u64)>(capacity);
        let (out, results) = mpsc::sync_channel(capacity);
        let generation = Arc::new(AtomicU64::new(0));
        let worker_generation = generation.clone();
        let worker = std::thread::Builder::new()
            .name("mercatia-tiles".into())
            .spawn(move || {
                while let Ok((requested, stamp)) = rx.recv() {
                    let result = if stamp != worker_generation.load(Ordering::Acquire) {
                        Err(Error::StaleGeneration)
                    } else {
                        let mut key = Some(requested.clone());
                        let mut found = None;
                        let mut warnings = Vec::new();
                        while let Some(current) = key {
                            if stamp != worker_generation.load(Ordering::Acquire) {
                                break;
                            }
                            if let Some(cache) = cache.as_mut() {
                                match cache.get(&current) {
                                    Ok(Some(tile)) => {
                                        found = Some(tile);
                                        break;
                                    }
                                    Ok(None) => {}
                                    Err(error) => warnings.push(format!("cache read: {error}")),
                                }
                            }
                            for source in sources.iter().filter(|s| {
                                s.manifest().id == current.source
                                    && s.manifest().version == current.version
                            }) {
                                match source.load_exact(&current) {
                                    Ok(mut tile) => {
                                        tile.warnings.append(&mut warnings);
                                        let mut tile = Arc::new(tile);
                                        if let Some(cache) = cache.as_mut()
                                            && let Err(error) = cache.put(tile.clone())
                                        {
                                            Arc::make_mut(&mut tile)
                                                .warnings
                                                .push(format!("cache write: {error}"));
                                        }
                                        found = Some(tile);
                                        break;
                                    }
                                    Err(error) => warnings.push(error.to_string()),
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                            key = current.parent();
                        }
                        found
                            .map(|tile| {
                                if tile.key == requested {
                                    tile
                                } else {
                                    let mut tile = (*tile).clone();
                                    tile.coverage = Coverage::Fallback {
                                        requested: requested.clone(),
                                    };
                                    Arc::new(tile)
                                }
                            })
                            .ok_or(Error::MissingCoverage)
                    };
                    if out
                        .send(Loaded {
                            generation: stamp,
                            requested,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|e| Error::InvalidData(format!("cannot spawn loader: {e}")))?;
        Ok(Self {
            requests: Some(tx),
            results,
            generation,
            worker: Some(worker),
            in_flight: 0,
            capacity,
        })
    }
    pub fn set_generation(&mut self, generation: u64) {
        self.generation.store(generation, Ordering::Release);
    }
    pub fn request(&mut self, key: TileKey, generation: u64) -> Result<()> {
        key.validate()?;
        if generation != self.generation.load(Ordering::Acquire) {
            return Err(Error::StaleGeneration);
        }
        if self.in_flight >= self.capacity {
            return Err(Error::BudgetExceeded);
        }
        self.requests
            .as_ref()
            .ok_or(Error::StaleGeneration)?
            .try_send((key, generation))
            .map_err(|_| Error::BudgetExceeded)?;
        self.in_flight += 1;
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Loaded> {
        loop {
            match self.results.try_recv() {
                Ok(result) => {
                    self.in_flight = self.in_flight.saturating_sub(1);
                    if result.generation == self.generation.load(Ordering::Acquire) {
                        return Some(result);
                    }
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return None,
            }
        }
    }
}
impl Drop for Loader {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::Release);
        self.requests.take();
        // At most capacity results fit in the result queue, so join cannot wait on a full queue.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
