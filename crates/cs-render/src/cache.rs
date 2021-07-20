//! Multi-tier bounded LRU tile cache with cache gradients and exact invalidation.

use cs_core::SequenceId;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheLevel {
    ProxyQuarter,
    PreviewHalf,
    MasterFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileCoord {
    pub tx: u32,
    pub ty: u32,
    pub tile_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileKey {
    pub sequence_id: SequenceId,
    pub frame_index: u64,
    pub coord: TileCoord,
    pub level: CacheLevel,
    pub graph_hash: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub invalidations: u64,
    pub current_bytes: u64,
    pub max_bytes: u64,
    pub entry_count: usize,
}

pub struct TileCache {
    max_bytes: u64,
    current_bytes: u64,
    entries: HashMap<TileKey, (PhotoBuffer, u64)>,
    lru: VecDeque<TileKey>,
    hits: u64,
    misses: u64,
    evictions: u64,
    invalidations: u64,
}

impl TileCache {
    pub fn new(max_bytes: u64) -> Self {
        Self {
            max_bytes: max_bytes.max(1024 * 1024),
            current_bytes: 0,
            entries: HashMap::new(),
            lru: VecDeque::new(),
            hits: 0,
            misses: 0,
            evictions: 0,
            invalidations: 0,
        }
    }

    pub fn get(&mut self, key: &TileKey) -> Option<&PhotoBuffer> {
        if self.entries.contains_key(key) {
            self.hits += 1;
            self.touch(key);
            return self.entries.get(key).map(|(b, _)| b);
        }
        self.misses += 1;
        None
    }

    pub fn insert(&mut self, key: TileKey, tile: PhotoBuffer) {
        let byte_len = (tile.data.len() * std::mem::size_of::<f32>()) as u64;
        if byte_len > self.max_bytes {
            return;
        }
        if let Some((_, old_bytes)) = self.entries.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old_bytes);
            self.lru.retain(|k| k != &key);
        }
        while self.current_bytes + byte_len > self.max_bytes {
            if let Some(oldest) = self.lru.pop_front() {
                if let Some((_, b)) = self.entries.remove(&oldest) {
                    self.current_bytes = self.current_bytes.saturating_sub(b);
                    self.evictions += 1;
                }
            } else {
                break;
            }
        }
        self.current_bytes += byte_len;
        self.lru.push_back(key.clone());
        self.entries.insert(key, (tile, byte_len));
    }

    /// Invalidates only tiles matching `(sequence_id, frame_range, coords)` so untouched tiles stay warm.
    pub fn invalidate_tiles(
        &mut self,
        sequence_id: SequenceId,
        frame_start: u64,
        frame_end_exclusive: u64,
        coords: &[(u32, u32)],
    ) -> usize {
        let to_remove: Vec<TileKey> = self
            .entries
            .keys()
            .filter(|k| {
                k.sequence_id == sequence_id
                    && k.frame_index >= frame_start
                    && k.frame_index < frame_end_exclusive
                    && (coords.is_empty() || coords.contains(&(k.coord.tx, k.coord.ty)))
            })
            .cloned()
            .collect();

        let count = to_remove.len();
        for key in to_remove {
            if let Some((_, bytes)) = self.entries.remove(&key) {
                self.current_bytes = self.current_bytes.saturating_sub(bytes);
                self.lru.retain(|k| k != &key);
                self.invalidations += 1;
            }
        }
        count
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            invalidations: self.invalidations,
            current_bytes: self.current_bytes,
            max_bytes: self.max_bytes,
            entry_count: self.entries.len(),
        }
    }

    fn touch(&mut self, key: &TileKey) {
        if let Some(pos) = self.lru.iter().position(|k| k == key) {
            self.lru.remove(pos);
            self.lru.push_back(key.clone());
        }
    }
}
