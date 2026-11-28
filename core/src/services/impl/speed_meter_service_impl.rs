use crate::config::{
    MIN_SPEED_WINDOW_SAMPLES,
    SLIDING_WINDOW_DURATION, SPEED_SAMPLE_INTERVAL_SECS,
};
use crate::services::SpeedMeterServiceTrait;
use std::collections::VecDeque;
use std::time::Instant;

/// Rolling Speed Meter calculation using a sliding window
pub struct SpeedMeterServiceImpl {
    samples: VecDeque<(Instant, u64)>,
    last_bytes: u64,
}

impl SpeedMeterServiceImpl {
    pub fn new(initial_bytes: u64) -> Self {
        let mut samples = VecDeque::with_capacity(16);
        samples.push_back((Instant::now(), initial_bytes));
        Self {
            samples,
            last_bytes: initial_bytes,
        }
    }

    pub fn update(&mut self, current_bytes: u64) -> f64 {
        let now = Instant::now();
        self.samples.push_back((now, current_bytes));
        self.last_bytes = current_bytes;

        // Keep sliding window
        while let Some(&(time, _)) = self.samples.front() {
            if now.duration_since(time) > SLIDING_WINDOW_DURATION && self.samples.len() > MIN_SPEED_WINDOW_SAMPLES {
                self.samples.pop_front();
            } else {
                break;
            }
        }

        if self.samples.len() < MIN_SPEED_WINDOW_SAMPLES {
            return 0.0;
        }

        let (first_time, first_bytes) = *self.samples.front().unwrap();
        let (last_time, last_bytes) = *self.samples.back().unwrap();

        let elapsed = last_time.duration_since(first_time).as_secs_f64();
        if elapsed > SPEED_SAMPLE_INTERVAL_SECS {
            let bytes_diff = (last_bytes.saturating_sub(first_bytes)) as f64;
            (bytes_diff / elapsed).max(0.0)
        } else {
            0.0
        }
    }
}

impl SpeedMeterServiceTrait for SpeedMeterServiceImpl {
    fn update(&mut self, current_bytes: u64) -> f64 {
        self.update(current_bytes)
    }
}
