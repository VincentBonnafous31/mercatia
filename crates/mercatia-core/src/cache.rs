//! Purgeable tile cache. Budgets track payload bytes in RAM and file bytes on disk.
//! The caller must exclusively own the cache directory while this object is alive.
use crate::{
    error::{Error, Result},
    tiles::{Coverage, Kind, Tile, TileData, TileKey, io_error, read_limited},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
const MARKER: &str = "mercatia-derived-cache-v1";
#[derive(Debug, Clone, Copy)]
pub struct Budgets {
    pub cpu_bytes: usize,
    pub disk_bytes: u64,
}
#[derive(Serialize, Deserialize)]
struct Header {
    key: TileKey,
    width: u32,
    height: u32,
}
pub struct TileCache {
    root: PathBuf,
    budgets: Budgets,
    ram: HashMap<TileKey, (Arc<Tile>, u64)>,
    tick: u64,
    cpu_bytes: usize,
}
impl TileCache {
    /// Source and cache roots must be disjoint, including their ancestors.
    /// Nonempty unmarked directories and filesystem links are rejected.
    pub fn open(root: impl AsRef<Path>, sources: &[PathBuf], budgets: Budgets) -> Result<Self> {
        let path = root.as_ref();
        // Validate the nearest existing parent before creating a directory.
        let mut existing = path;
        while !existing.exists() {
            existing = existing
                .parent()
                .ok_or_else(|| Error::InvalidData("cache has no parent".into()))?;
        }
        let ancestor = existing.canonicalize().map_err(|e| io_error(existing, e))?;
        let sources: Vec<_> = sources
            .iter()
            .map(|p| p.canonicalize().map_err(|e| io_error(p, e)))
            .collect::<Result<_>>()?;
        if sources.iter().any(|s| ancestor.starts_with(s)) {
            return Err(Error::InvalidData("cache overlaps prepared source".into()));
        }
        std::fs::create_dir_all(path).map_err(|e| io_error(path, e))?;
        let root = path.canonicalize().map_err(|e| io_error(path, e))?;
        if sources
            .iter()
            .any(|s| root.starts_with(s) || s.starts_with(&root))
        {
            return Err(Error::InvalidData("cache overlaps prepared source".into()));
        }
        let marker = root.join(".mercatia-cache");
        if marker.exists() {
            if std::fs::symlink_metadata(&marker)
                .map_err(|e| io_error(&marker, e))?
                .file_type()
                .is_symlink()
                || read_limited(&marker, 128)? != MARKER.as_bytes()
            {
                return Err(Error::InvalidData("invalid cache marker".into()));
            }
        } else {
            if std::fs::read_dir(&root)
                .map_err(|e| io_error(&root, e))?
                .next()
                .is_some()
            {
                return Err(Error::InvalidData(
                    "cache directory is not empty or owned".into(),
                ));
            }
            std::fs::write(&marker, MARKER).map_err(|e| io_error(&marker, e))?;
        }
        let cache = Self {
            root,
            budgets,
            ram: HashMap::new(),
            tick: 0,
            cpu_bytes: 0,
        };
        cache.evict_disk(0)?;
        Ok(cache)
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn cpu_bytes(&self) -> usize {
        self.cpu_bytes
    }
    fn files(&self) -> Result<Vec<(PathBuf, u64, SystemTime)>> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&self.root).map_err(|e| io_error(&self.root, e))? {
            let entry = entry.map_err(|e| io_error(&self.root, e))?;
            if entry.file_name() == ".mercatia-cache" {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| io_error(&path, e))?;
            if !kind.is_file() || path.extension().and_then(|v| v.to_str()) != Some("tile") {
                return Err(Error::InvalidData("foreign file or link in cache".into()));
            }
            let meta = entry.metadata().map_err(|e| io_error(&path, e))?;
            files.push((
                path,
                meta.len(),
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            ));
        }
        Ok(files)
    }
    pub fn disk_bytes(&self) -> Result<u64> {
        Ok(self.files()?.iter().map(|v| v.1).sum())
    }
    fn evict_disk(&self, incoming: u64) -> Result<()> {
        if incoming > self.budgets.disk_bytes {
            return Err(Error::BudgetExceeded);
        }
        let mut files = self.files()?;
        files.sort_by_key(|v| v.2);
        let mut used = files.iter().map(|v| v.1).sum::<u64>();
        for (path, size, _) in files {
            if used <= self.budgets.disk_bytes - incoming {
                break;
            }
            std::fs::remove_file(&path).map_err(|e| io_error(&path, e))?;
            used -= size;
        }
        Ok(())
    }
    fn encode(tile: &Tile) -> Result<Vec<u8>> {
        tile.key.validate()?;
        if !(2..=4097).contains(&tile.width)
            || !(2..=4097).contains(&tile.height)
            || tile.bounds != tile.key.bounds()?
            || tile.bytes() != tile.width as usize * tile.height as usize * 4
        {
            return Err(Error::InvalidData("invalid cache tile".into()));
        }
        let header = serde_json::to_vec(&Header {
            key: tile.key.clone(),
            width: tile.width,
            height: tile.height,
        })
        .map_err(|e| Error::InvalidData(e.to_string()))?;
        let mut bytes = Vec::with_capacity(4 + header.len() + tile.bytes());
        bytes.extend((header.len() as u32).to_le_bytes());
        bytes.extend(header);
        match (&tile.key.kind, &tile.data) {
            (Kind::Imagery, TileData::Imagery(v)) => bytes.extend(v),
            (Kind::Height, TileData::Height(v)) => {
                if v.iter().any(|v| {
                    v.is_infinite() || (v.is_finite() && !(-100_000.0..=100_000.0).contains(v))
                }) {
                    return Err(Error::InvalidData("invalid cached height".into()));
                }
                for v in v {
                    bytes.extend(v.to_le_bytes());
                }
            }
            _ => return Err(Error::InvalidData("cache kind mismatch".into())),
        }
        Ok(bytes)
    }
    fn decode(path: &Path) -> Result<Tile> {
        let bytes = read_limited(path, 128 * 1024 * 1024)?;
        if bytes.len() < 4 {
            return Err(Error::InvalidData("truncated cache header".into()));
        }
        let n = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        if n > 4096 || n > bytes.len() - 4 {
            return Err(Error::InvalidData("invalid cache header".into()));
        }
        let header: Header = serde_json::from_slice(&bytes[4..4 + n])
            .map_err(|e| Error::InvalidData(e.to_string()))?;
        header.key.validate()?;
        let raw = &bytes[4 + n..];
        let data = match header.key.kind {
            Kind::Imagery => TileData::Imagery(raw.to_vec()),
            Kind::Height => {
                if raw.len() % 4 != 0 {
                    return Err(Error::InvalidData("truncated cached heights".into()));
                }
                TileData::Height(
                    raw.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
                        .collect(),
                )
            }
        };
        let tile = Tile {
            bounds: header.key.bounds()?,
            key: header.key,
            width: header.width,
            height: header.height,
            data,
            coverage: Coverage::Exact,
            warnings: vec![],
        };
        Self::encode(&tile)?;
        Ok(tile)
    }
    fn remember(&mut self, tile: Arc<Tile>) {
        if tile.bytes() > self.budgets.cpu_bytes {
            return;
        }
        if let Some((old, _)) = self.ram.remove(&tile.key) {
            self.cpu_bytes -= old.bytes();
        }
        while self.cpu_bytes + tile.bytes() > self.budgets.cpu_bytes {
            let Some(key) = self
                .ram
                .iter()
                .min_by_key(|(_, (_, tick))| tick)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some((old, _)) = self.ram.remove(&key) {
                self.cpu_bytes -= old.bytes();
            }
        }
        self.tick = self.tick.saturating_add(1);
        self.cpu_bytes += tile.bytes();
        self.ram.insert(tile.key.clone(), (tile, self.tick));
    }
    pub fn get(&mut self, key: &TileKey) -> Result<Option<Arc<Tile>>> {
        key.validate()?;
        self.tick = self.tick.saturating_add(1);
        if let Some((tile, tick)) = self.ram.get_mut(key) {
            *tick = self.tick;
            return Ok(Some(tile.clone()));
        }
        let prefix = Self::prefix(key);
        for (path, _, _) in self.files()? {
            if !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix))
            {
                continue;
            }
            let tile = Self::decode(&path)?;
            if tile.key != *key {
                continue;
            } // A hash collision never substitutes another source.
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .map_err(|e| io_error(&path, e))?;
            file.set_times(std::fs::FileTimes::new().set_modified(SystemTime::now()))
                .map_err(|e| io_error(&path, e))?;
            let tile = Arc::new(tile);
            self.remember(tile.clone());
            return Ok(Some(tile));
        }
        Ok(None)
    }
    fn prefix(key: &TileKey) -> String {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hash);
        format!("{:016x}-", hash.finish())
    }
    pub fn put(&mut self, tile: Arc<Tile>) -> Result<()> {
        let bytes = Self::encode(&tile)?;
        if bytes.len() as u64 > self.budgets.disk_bytes {
            return Err(Error::BudgetExceeded);
        }
        let prefix = Self::prefix(&tile.key);
        // Probe collision slots; full keys are always checked on disk reads.
        let mut slot = 0_u64;
        let path = loop {
            let candidate = self.root.join(format!("{prefix}{slot}.tile"));
            if !candidate.exists() {
                break candidate;
            }
            if std::fs::symlink_metadata(&candidate)
                .map_err(|e| io_error(&candidate, e))?
                .file_type()
                .is_symlink()
            {
                return Err(Error::InvalidData("cache entry is a link".into()));
            }
            if Self::decode(&candidate)?.key == tile.key {
                std::fs::remove_file(&candidate).map_err(|e| io_error(&candidate, e))?;
                break candidate;
            }
            slot = slot.checked_add(1).ok_or(Error::BudgetExceeded)?;
        };
        self.evict_disk(bytes.len() as u64)?;
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| io_error(&path, e))?;
        if let Err(error) = file.write_all(&bytes) {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(io_error(&path, error));
        }
        self.remember(tile);
        Ok(())
    }
    /// Deletes only owned tile files, never a directory or a prepared source.
    pub fn purge(&mut self) -> Result<()> {
        let files = self.files()?;
        for (path, _, _) in files {
            std::fs::remove_file(&path).map_err(|e| io_error(&path, e))?;
        }
        self.ram.clear();
        self.cpu_bytes = 0;
        Ok(())
    }
}
