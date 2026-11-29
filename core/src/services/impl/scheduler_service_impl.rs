use crate::config::{
    MAX_CONNECTIONS, MAX_SEGMENTS_LIMIT, MIN_CONNECTIONS, MIN_SPLIT_THRESHOLD_BYTES,
};
use crate::services::DownloadSegment;
use crate::services::{SchedulerServiceTrait, WorkerAssignment};

/// Work-stealing segment scheduler: idle connections split the largest remaining segment.
pub struct SchedulerServiceImpl {
    pub total_bytes: u64,
    pub segments: Vec<DownloadSegment>,
    pub max_segments: usize,
    next_segment_id: u32,
}

impl SchedulerServiceImpl {
    pub fn new(total_bytes: u64, initial_connections: usize) -> Self {
        let n = initial_connections.clamp(MIN_CONNECTIONS, MAX_CONNECTIONS);
        let mut segments = Vec::with_capacity(n);
        let chunk_size = total_bytes / (n as u64);

        for i in 0..n {
            let start = (i as u64) * chunk_size;
            let end = if i == n - 1 {
                total_bytes - 1
            } else {
                start + chunk_size - 1
            };

            segments.push(DownloadSegment {
                segment_id: i as u32,
                start_offset: start,
                end_offset: end,
                downloaded_bytes: 0,
                is_active: false,
                is_completed: false,
            });
        }

        Self {
            total_bytes,
            segments,
            max_segments: MAX_SEGMENTS_LIMIT,
            next_segment_id: n as u32,
        }
    }

    /// Rebuilds the scheduler from segments saved on pause or restart.
    /// Returns None when the layout does not cover the file without gaps or overlaps.
    pub fn from_saved(total_bytes: u64, mut segments: Vec<DownloadSegment>) -> Option<Self> {
        if total_bytes == 0 || !saved_segments_cover(total_bytes, &segments) {
            return None;
        }
        for seg in &mut segments {
            seg.is_active = false;
            if seg.downloaded_bytes >= seg.total_bytes() {
                seg.is_completed = true;
                seg.downloaded_bytes = seg.total_bytes();
            }
        }
        let next_segment_id = segments.iter().map(|s| s.segment_id).max().unwrap_or(0) + 1;
        Some(Self {
            total_bytes,
            segments,
            max_segments: MAX_SEGMENTS_LIMIT,
            next_segment_id,
        })
    }

    /// Claim unworked segment or steal work from the largest remaining segment
    pub fn request_work(&mut self) -> Option<WorkerAssignment> {
        // 1. First priority: find an inactive, non-completed initial segment
        for seg in self.segments.iter_mut() {
            if !seg.is_active && !seg.is_completed {
                seg.is_active = true;
                return Some(WorkerAssignment {
                    segment_id: seg.segment_id,
                    resume_offset: seg.start_offset + seg.downloaded_bytes,
                    end_offset: seg.end_offset,
                });
            }
        }

        // 2. Second priority: work-stealing dynamic split
        if self.segments.len() >= self.max_segments {
            return None;
        }

        let mut candidate_idx = None;
        let mut max_remaining = 0;

        for (idx, seg) in self.segments.iter().enumerate() {
            if seg.is_active && !seg.is_completed {
                let remaining = seg.remaining_bytes();
                if remaining >= MIN_SPLIT_THRESHOLD_BYTES && remaining > max_remaining {
                    max_remaining = remaining;
                    candidate_idx = Some(idx);
                }
            }
        }

        let idx = candidate_idx?;
        let half = max_remaining / 2;

        let target_seg = &mut self.segments[idx];
        let original_end = target_seg.end_offset;
        let split_point = original_end - half;

        // Clamp the existing segment
        target_seg.end_offset = split_point;

        // Allocate the new stolen segment
        let new_id = self.next_segment_id;
        self.next_segment_id += 1;

        let new_seg = DownloadSegment {
            segment_id: new_id,
            start_offset: split_point + 1,
            end_offset: original_end,
            downloaded_bytes: 0,
            is_active: true,
            is_completed: false,
        };

        let assignment = WorkerAssignment {
            segment_id: new_id,
            resume_offset: split_point + 1,
            end_offset: original_end,
        };

        self.segments.push(new_seg);
        Some(assignment)
    }

    pub fn record_progress(&mut self, segment_id: u32, bytes_written: u64) {
        if let Some(seg) = self.segments.iter_mut().find(|s| s.segment_id == segment_id) {
            seg.downloaded_bytes += bytes_written;
            if seg.downloaded_bytes >= seg.total_bytes() {
                seg.is_completed = true;
                seg.is_active = false;
            }
        }
    }

    pub fn is_all_completed(&self) -> bool {
        self.segments.iter().all(|s| s.is_completed)
    }

    /// Current last byte of a segment. It can shrink while a worker is streaming,
    /// when another worker steals the back half.
    pub fn segment_end(&self, segment_id: u32) -> Option<u64> {
        self.segments.iter().find(|s| s.segment_id == segment_id).map(|s| s.end_offset)
    }

    /// Hands an unfinished segment back so any worker can resume it.
    pub fn release(&mut self, segment_id: u32) {
        if let Some(seg) = self.segments.iter_mut().find(|s| s.segment_id == segment_id) {
            if !seg.is_completed {
                seg.is_active = false;
            }
        }
    }

    pub fn get_segments(&self) -> Vec<DownloadSegment> {
        self.segments.clone()
    }
}

/// True when `segments` tile `[0, total_bytes)` without gaps or overlaps.
pub fn saved_segments_cover(total_bytes: u64, segments: &[DownloadSegment]) -> bool {
    if segments.is_empty() || total_bytes == 0 {
        return false;
    }
    let mut ordered: Vec<&DownloadSegment> = segments.iter().collect();
    ordered.sort_by_key(|s| s.start_offset);
    if ordered[0].start_offset != 0 {
        return false;
    }
    let mut next = 0u64;
    for seg in ordered {
        if seg.end_offset < seg.start_offset {
            return false;
        }
        if seg.start_offset != next {
            return false;
        }
        if seg.downloaded_bytes > seg.total_bytes() {
            return false;
        }
        next = seg.end_offset.saturating_add(1);
    }
    next == total_bytes
}

impl SchedulerServiceTrait for SchedulerServiceImpl {
    fn request_work(&mut self) -> Option<WorkerAssignment> {
        self.request_work()
    }

    fn record_progress(&mut self, segment_id: u32, bytes_written: u64) {
        self.record_progress(segment_id, bytes_written);
    }

    fn is_all_completed(&self) -> bool {
        self.is_all_completed()
    }

    fn get_segments(&self) -> Vec<DownloadSegment> {
        self.get_segments()
    }
}
