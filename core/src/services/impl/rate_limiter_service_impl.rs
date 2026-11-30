use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use crate::services::*;

/// Shared download bandwidth limit for every HTTP download (token bucket, allowing a
/// little debt so large chunks don't stall). 0 = unlimited.
pub struct RateLimiterServiceImpl {
    rate: AtomicU64,
    state: parking_lot::Mutex<(f64, Instant)>,
}

impl RateLimiterServiceImpl {
    /// The one limiter shared by every download.
    pub fn global() -> &'static RateLimiterServiceImpl {
        static LIMITER: std::sync::OnceLock<RateLimiterServiceImpl> = std::sync::OnceLock::new();
        LIMITER.get_or_init(|| RateLimiterServiceImpl { rate: AtomicU64::new(0), state: parking_lot::Mutex::new((0.0, Instant::now())) })
    }
}

impl RateLimiterServiceTrait for RateLimiterServiceImpl {
    /// Sets the shared limit in bytes per second (0 = no limit).
    fn set_limit(&self, bytes_per_sec: u64) {
        let l = self;
        l.rate.store(bytes_per_sec, Ordering::Relaxed);
        *l.state.lock() = (bytes_per_sec as f64, Instant::now());
    }

    fn limit(&self) -> u64 {
        self.rate.load(Ordering::Relaxed)
    }

    /// Bytes downloaded within the last `window` (for the download quota).
    fn bytes_within(&self, window: std::time::Duration) -> u64 {
        let mut log = quota_log().lock();
        let now = Instant::now();
        while log.front().is_some_and(|(t, _)| now.duration_since(*t) > window) {
            log.pop_front();
        }
        log.iter().map(|(_, b)| *b).sum()
    }

    /// Waits until `bytes` may be written under the current limit.
    fn acquire(&'static self, bytes: usize) -> impl std::future::Future<Output = ()> + Send {
        async move {
            record_quota(bytes as u64);
            let l = self;
            let rate = l.rate.load(Ordering::Relaxed);
            if rate == 0 {
                return;
            }
            let wait = {
                let mut s = l.state.lock();
                let now = Instant::now();
                let rate_f = rate as f64;
                // Refill, capped at one second of burst.
                s.0 = (s.0 + now.duration_since(s.1).as_secs_f64() * rate_f).min(rate_f);
                s.1 = now;
                s.0 -= bytes as f64;
                if s.0 >= 0.0 {
                    0.0
                } else {
                    -s.0 / rate_f
                }
            };
            if wait > 0.0 {
                tokio::time::sleep(std::time::Duration::from_secs_f64(wait.min(5.0))).await;
            }
        }
    }
}

/// Per-second buckets of downloaded bytes, kept for up to 7 days (download quota).
pub(crate) fn quota_log() -> &'static parking_lot::Mutex<VecDeque<(Instant, u64)>> {
    static LOG: std::sync::OnceLock<parking_lot::Mutex<VecDeque<(Instant, u64)>>> = std::sync::OnceLock::new();
    LOG.get_or_init(|| parking_lot::Mutex::new(VecDeque::new()))
}

pub(crate) fn record_quota(bytes: u64) {
    crate::services::StatsServiceTrait::record_bytes(crate::services::StatsServiceImpl::global(), bytes);
    let mut log = quota_log().lock();
    let now = Instant::now();
    match log.back_mut() {
        Some((t, b)) if now.duration_since(*t).as_secs() < 1 => *b += bytes,
        _ => log.push_back((now, bytes)),
    }
    while log.front().is_some_and(|(t, _)| now.duration_since(*t).as_secs() > 7 * 24 * 3600) {
        log.pop_front();
    }
}

