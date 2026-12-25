use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

/// Snapshot of an active segment used for proportional EWMA work-stealing decisions.
#[derive(Debug, Clone, Copy)]
pub struct ActiveSegmentInfo {
    pub worker_id: usize,
    pub next_offset: u64,
    pub end_offset: u64,
    pub ewma_bps: f64,
}

impl ActiveSegmentInfo {
    pub fn remaining_bytes(&self) -> u64 {
        self.end_offset.saturating_sub(self.next_offset)
    }

    pub fn estimated_remaining_secs(&self) -> f64 {
        if self.ewma_bps <= 1.0 {
            return f64::INFINITY;
        }
        self.remaining_bytes() as f64 / self.ewma_bps
    }
}

/// Proportional steal decision: gives `[split_at, end_offset)` to the idle worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StealDecision {
    pub target_worker_id: usize,
    pub split_at: u64,
    pub end_offset: u64,
}

/// Exponentially Weighted Moving Average speed tracker.
#[derive(Debug, Clone, Copy)]
pub struct EwmaTracker {
    alpha: f64,
    bps: f64,
}

impl EwmaTracker {
    pub fn new(alpha: f64) -> Self {
        Self {
            alpha: alpha.clamp(0.05, 0.9),
            bps: 0.0,
        }
    }

    pub fn record(&mut self, sample_bps: f64) -> f64 {
        if self.bps <= 0.0 {
            self.bps = sample_bps.max(0.0);
        } else {
            self.bps = self.alpha * sample_bps.max(0.0) + (1.0 - self.alpha) * self.bps;
        }
        self.bps
    }

    pub fn bps(&self) -> f64 {
        self.bps
    }
}

/// Sliding-window speed meter sampled over uniform clock ticks to eliminate per-chunk jitter.
#[derive(Debug, Clone)]
pub struct RollingSpeedMeter {
    max_buckets: usize,
    buckets: VecDeque<(u64, f64)>,
}

impl RollingSpeedMeter {
    pub fn new(max_buckets: usize) -> Self {
        Self {
            max_buckets: max_buckets.clamp(2, 24),
            buckets: VecDeque::with_capacity(max_buckets.clamp(2, 24)),
        }
    }

    pub fn set_window(&mut self, max_buckets: usize) {
        self.max_buckets = max_buckets.clamp(2, 24);
        while self.buckets.len() > self.max_buckets {
            self.buckets.pop_front();
        }
    }

    pub fn record_tick(&mut self, bytes: u64, dt_secs: f64) -> u64 {
        let dt = dt_secs.clamp(0.05, 5.0);
        if self.buckets.len() >= self.max_buckets {
            self.buckets.pop_front();
        }
        self.buckets.push_back((bytes, dt));
        self.bps()
    }

    pub fn bps(&self) -> u64 {
        let total_bytes: u64 = self.buckets.iter().map(|(b, _)| *b).sum();
        let total_dt: f64 = self.buckets.iter().map(|(_, t)| *t).sum();
        if total_dt <= 0.0 || total_bytes == 0 {
            return 0;
        }
        (total_bytes as f64 / total_dt).round() as u64
    }
}

pub fn eta_seconds(remaining_bytes: u64, speed_bps: u64) -> Option<u64> {
    if remaining_bytes == 0 {
        return Some(0);
    }
    if speed_bps == 0 {
        return None;
    }
    Some(remaining_bytes / speed_bps)
}

/// Computes a proportional tail steal from the slowest active worker.
/// Skips stealing if remaining time is under `2 * rtt_plus_handshake_secs` or
/// if either half would fall below `min_split_bytes`.
pub fn choose_proportional_steal(
    idle_worker_bps: f64,
    active_segments: &[ActiveSegmentInfo],
    min_split_bytes: u64,
    rtt_plus_handshake_secs: f64,
) -> Option<StealDecision> {
    let min_chunk = min_split_bytes.max(64 * 1024);
    let candidate = active_segments
        .iter()
        .filter(|s| s.remaining_bytes() >= min_chunk.saturating_mul(2))
        .max_by(|a, b| {
            a.estimated_remaining_secs()
                .partial_cmp(&b.estimated_remaining_secs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;

    if candidate.estimated_remaining_secs() < 2.0 * rtt_plus_handshake_secs {
        return None;
    }

    let remaining = candidate.remaining_bytes();
    let slow_bps = candidate.ewma_bps.max(1.0);
    let fast_bps = idle_worker_bps.max(slow_bps);
    let ratio = (fast_bps / (fast_bps + slow_bps)).clamp(0.2, 0.8);

    let mut steal_len = ((remaining as f64) * ratio).round() as u64;
    steal_len = steal_len.clamp(min_chunk, remaining - min_chunk);
    let split_at = candidate.end_offset - steal_len;

    Some(StealDecision {
        target_worker_id: candidate.worker_id,
        split_at,
        end_offset: candidate.end_offset,
    })
}

/// Additive-Increase / Multiplicative-Decrease connection auto-tuner.
#[derive(Debug, Clone)]
pub struct AimdController {
    min_conns: usize,
    max_conns: usize,
    current_conns: usize,
    last_total_bps: f64,
}

impl AimdController {
    pub fn new(min_conns: usize, max_conns: usize, initial_conns: usize) -> Self {
        let min_c = min_conns.max(1);
        let max_c = max_conns.max(min_c);
        Self {
            min_conns: min_c,
            max_conns: max_c,
            current_conns: initial_conns.clamp(min_c, max_c),
            last_total_bps: 0.0,
        }
    }

    pub fn current(&self) -> usize {
        self.current_conns
    }

    pub fn on_throughput_sample(&mut self, total_bps: f64) -> usize {
        if self.last_total_bps <= 0.0 {
            self.last_total_bps = total_bps;
            return self.current_conns;
        }
        if total_bps > self.last_total_bps * 1.10 && self.current_conns < self.max_conns {
            self.current_conns = (self.current_conns + 2).min(self.max_conns);
        }
        self.last_total_bps = total_bps;
        self.current_conns
    }

    pub fn on_congestion_or_429(&mut self) -> usize {
        self.current_conns = (self.current_conns / 2).max(self.min_conns);
        self.current_conns
    }
}

/// Global token-bucket bandwidth limiter shared across all download workers.
pub struct TokenBucketLimiter {
    limit_bps: AtomicU64,
    state: Mutex<(f64, Instant)>,
}

impl TokenBucketLimiter {
    pub fn new(limit_bps: Option<u64>) -> Self {
        let cap = limit_bps.unwrap_or(0);
        Self {
            limit_bps: AtomicU64::new(cap),
            state: Mutex::new((cap as f64, Instant::now())),
        }
    }

    pub fn set_limit(&self, limit_bps: Option<u64>) {
        self.limit_bps.store(limit_bps.unwrap_or(0), Ordering::Relaxed);
    }

    pub fn limit(&self) -> Option<u64> {
        match self.limit_bps.load(Ordering::Relaxed) {
            0 => None,
            v => Some(v),
        }
    }

    #[inline]
    pub async fn acquire(&self, bytes: usize) {
        let rate = self.limit_bps.load(Ordering::Relaxed);
        if rate == 0 || bytes == 0 {
            return;
        }
        loop {
            let sleep_dur = {
                let mut guard = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(guard.1).as_secs_f64();
                guard.1 = now;
                let max_burst = (rate as f64).max(65_536.0);
                guard.0 = (guard.0 + elapsed * rate as f64).min(max_burst);

                let needed = bytes as f64;
                if guard.0 >= needed {
                    guard.0 -= needed;
                    None
                } else {
                    let deficit = needed - guard.0;
                    Some(Duration::from_secs_f64((deficit / rate as f64).min(0.25)))
                }
            };

            match sleep_dur {
                None => return,
                Some(d) => tokio::time::sleep(d).await,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steals_proportionally_and_respects_rtt_guard() {
        let segs = vec![ActiveSegmentInfo {
            worker_id: 0,
            next_offset: 0,
            end_offset: 10_000_000,
            ewma_bps: 1_000_000.0, // 10s left
        }];

        // Idle worker is 3x faster -> steals ~75% of tail.
        let decision = choose_proportional_steal(3_000_000.0, &segs, 1_000_000, 0.25).unwrap();
        assert_eq!(decision.target_worker_id, 0);
        assert_eq!(decision.end_offset, 10_000_000);
        assert_eq!(decision.split_at, 2_500_000);

        // If remaining time (10s) is < 2 * RTT guard (12s), skip stealing.
        assert!(choose_proportional_steal(3_000_000.0, &segs, 1_000_000, 6.0).is_none());
    }

    #[test]
    fn aimd_scales_up_on_gain_and_halves_on_429() {
        let mut aimd = AimdController::new(1, 16, 4);
        assert_eq!(aimd.on_throughput_sample(10_000_000.0), 4);
        assert_eq!(aimd.on_throughput_sample(12_000_000.0), 6);
        assert_eq!(aimd.on_congestion_or_429(), 3);
        assert_eq!(aimd.on_congestion_or_429(), 1);
    }

    #[test]
    fn rolling_speed_meter_smooths_bursty_ticks() {
        let mut meter = RollingSpeedMeter::new(4);
        assert_eq!(meter.record_tick(1_000_000, 0.25), 4_000_000);
        // Bursty uneven ticks totaling 2_000_000 B across 1.0 s -> smooth 2_000_000 B/s.
        let mut meter2 = RollingSpeedMeter::new(4);
        meter2.record_tick(900_000, 0.25);
        meter2.record_tick(100_000, 0.25);
        meter2.record_tick(700_000, 0.25);
        let smooth = meter2.record_tick(300_000, 0.25);
        assert_eq!(smooth, 2_000_000);
        assert_eq!(eta_seconds(10_000_000, smooth), Some(5));
        assert_eq!(eta_seconds(100, 0), None);
    }
}
