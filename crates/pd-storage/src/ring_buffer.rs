use std::collections::BTreeMap;

use bytes::{BufMut, Bytes, BytesMut};

use crate::error::Result;
use crate::intervals::ByteRange;
use crate::sparse::SparseStagingFile;

/// Coalesces small incoming network byte chunks in RAM into larger sequential writes,
/// reducing SSD write amplification and NTFS sparse extent fragmentation.
pub struct WriteCoalescer {
    max_total_bytes: usize,
    segment_flush_bytes: usize,
    buffered_bytes: usize,
    /// Map keyed by start_offset -> contiguous buffer run.
    pending: BTreeMap<u64, BytesMut>,
}

impl WriteCoalescer {
    pub fn new(max_total_bytes: usize, segment_flush_bytes: usize) -> Self {
        Self {
            max_total_bytes: max_total_bytes.max(64 * 1024),
            segment_flush_bytes: segment_flush_bytes.max(16 * 1024),
            buffered_bytes: 0,
            pending: BTreeMap::new(),
        }
    }

    pub fn buffered_bytes(&self) -> usize {
        self.buffered_bytes
    }

    /// Appends `[offset, offset + data.len())` into the RAM ring buffer, merging contiguous runs.
    /// Returns any contiguous ranges flushed to `file` when thresholds are exceeded.
    pub fn push(
        &mut self,
        offset: u64,
        data: Bytes,
        file: &SparseStagingFile,
    ) -> Result<Vec<ByteRange>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }
        self.buffered_bytes += data.len();

        // Check if an existing buffered block ends exactly at `offset`.
        let prev_key = self
            .pending
            .range(..=offset)
            .next_back()
            .filter(|(k, v)| **k + v.len() as u64 == offset)
            .map(|(k, _)| *k);

        if let Some(k) = prev_key {
            if let Some(buf) = self.pending.get_mut(&k) {
                buf.put_slice(&data);
            }
        } else {
            let mut buf = BytesMut::with_capacity(data.len().max(64 * 1024));
            buf.put_slice(&data);
            self.pending.insert(offset, buf);
        }

        self.merge_adjacent_after(offset);

        let mut flushed = Vec::new();
        // Flush any individual contiguous run that grew past `segment_flush_bytes`.
        let ready_keys: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, buf)| buf.len() >= self.segment_flush_bytes)
            .map(|(k, _)| *k)
            .collect();

        for k in ready_keys {
            if let Some(range) = self.flush_key(k, file)? {
                flushed.push(range);
            }
        }

        // If global RAM budget is still exceeded, flush largest runs until under budget.
        while self.buffered_bytes > self.max_total_bytes {
            let largest_key = self
                .pending
                .iter()
                .max_by_key(|(_, b)| b.len())
                .map(|(k, _)| *k);
            let Some(k) = largest_key else { break };
            if let Some(range) = self.flush_key(k, file)? {
                flushed.push(range);
            }
        }

        Ok(flushed)
    }

    pub fn flush_all(&mut self, file: &SparseStagingFile) -> Result<Vec<ByteRange>> {
        let keys: Vec<u64> = self.pending.keys().copied().collect();
        let mut flushed = Vec::with_capacity(keys.len());
        for k in keys {
            if let Some(range) = self.flush_key(k, file)? {
                flushed.push(range);
            }
        }
        Ok(flushed)
    }

    fn flush_key(&mut self, key: u64, file: &SparseStagingFile) -> Result<Option<ByteRange>> {
        let Some(buf) = self.pending.remove(&key) else {
            return Ok(None);
        };
        let len = buf.len();
        self.buffered_bytes = self.buffered_bytes.saturating_sub(len);
        file.write_all_at(key, &buf)?;
        Ok(Some(ByteRange {
            start: key,
            end: key + len as u64,
        }))
    }

    fn merge_adjacent_after(&mut self, near_offset: u64) {
        let target_key = self
            .pending
            .range(..=near_offset)
            .next_back()
            .map(|(k, _)| *k);
        let Some(k) = target_key else { return };
        let next_start = k + self.pending[&k].len() as u64;
        if let Some(next_buf) = self.pending.remove(&next_start) {
            if let Some(cur) = self.pending.get_mut(&k) {
                cur.put_slice(&next_buf);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sparse::staging_path_for;
    use tempfile::tempdir;

    #[test]
    fn coalesces_adjacent_chunks_and_flushes_at_threshold() {
        let dir = tempdir().unwrap();
        let target = dir.path().join("coalesce.bin");
        let file = SparseStagingFile::open_or_create(&staging_path_for(&target), Some(40_000)).unwrap();

        let mut cache = WriteCoalescer::new(128 * 1024, 32 * 1024);
        assert!(cache.push(0, Bytes::from(vec![1u8; 8192]), &file).unwrap().is_empty());
        assert!(cache.push(8192, Bytes::from(vec![2u8; 8192]), &file).unwrap().is_empty());
        assert_eq!(cache.buffered_bytes(), 16_384);

        // Next contiguous write crosses 32 KiB threshold and flushes in one run.
        let flushed = cache.push(16_384, Bytes::from(vec![3u8; 16_384]), &file).unwrap();
        assert_eq!(flushed, vec![ByteRange { start: 0, end: 32_768 }]);
        assert_eq!(cache.buffered_bytes(), 0);
    }
}
