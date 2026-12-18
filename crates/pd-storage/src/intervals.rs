use serde::{Deserialize, Serialize};

/// Half-open byte interval `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteRange {
    pub start: u64,
    pub end: u64,
}

impl ByteRange {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.start >= self.end
    }
}

/// Disjoint, sorted set of completed byte ranges `[start, end)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteIntervalSet {
    ranges: Vec<ByteRange>,
}

impl ByteIntervalSet {
    pub fn new() -> Self {
        Self { ranges: Vec::new() }
    }

    pub fn ranges(&self) -> &[ByteRange] {
        &self.ranges
    }

    /// Inserts `[start, end)` and coalesces any overlapping or adjacent ranges.
    pub fn add_range(&mut self, start: u64, end: u64) {
        if start >= end {
            return;
        }
        self.ranges.push(ByteRange { start, end });
        self.ranges.sort_by_key(|r| (r.start, r.end));

        let mut merged: Vec<ByteRange> = Vec::with_capacity(self.ranges.len());
        for range in self.ranges.drain(..) {
            if let Some(last) = merged.last_mut() {
                if range.start <= last.end {
                    last.end = last.end.max(range.end);
                    continue;
                }
            }
            merged.push(range);
        }
        self.ranges = merged;
    }

    pub fn total_downloaded(&self) -> u64 {
        self.ranges.iter().map(ByteRange::len).sum()
    }

    /// Returns missing half-open intervals `[start, end)` needed to reach `total_len`.
    pub fn missing_ranges(&self, total_len: u64) -> Vec<ByteRange> {
        if total_len == 0 {
            return Vec::new();
        }
        let mut missing = Vec::new();
        let mut cursor = 0u64;
        for r in &self.ranges {
            if r.start >= total_len {
                break;
            }
            if r.start > cursor {
                missing.push(ByteRange {
                    start: cursor,
                    end: r.start.min(total_len),
                });
            }
            cursor = cursor.max(r.end.min(total_len));
        }
        if cursor < total_len {
            missing.push(ByteRange {
                start: cursor,
                end: total_len,
            });
        }
        missing
    }

    pub fn is_complete(&self, total_len: u64) -> bool {
        total_len > 0 && self.missing_ranges(total_len).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_overlapping_and_adjacent_intervals() {
        let mut set = ByteIntervalSet::new();
        set.add_range(100, 200);
        set.add_range(0, 100);
        set.add_range(250, 400);
        set.add_range(190, 260);

        assert_eq!(set.ranges(), &[ByteRange { start: 0, end: 400 }]);
        assert_eq!(set.total_downloaded(), 400);
        assert!(set.is_complete(400));
    }

    #[test]
    fn computes_missing_gaps_accurately() {
        let mut set = ByteIntervalSet::new();
        set.add_range(0, 100);
        set.add_range(300, 500);

        assert_eq!(
            set.missing_ranges(600),
            vec![
                ByteRange { start: 100, end: 300 },
                ByteRange { start: 500, end: 600 },
            ]
        );
        assert!(!set.is_complete(600));
    }
}
