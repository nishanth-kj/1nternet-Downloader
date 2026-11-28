

/// Service trait defining dynamic work-stealing scheduler contract
pub trait SchedulerServiceTrait: Send + Sync {
    fn request_work(&mut self) -> Option<crate::services::WorkerAssignment>;
    fn record_progress(&mut self, segment_id: u32, bytes_written: u64);
    fn is_all_completed(&self) -> bool;
    fn get_segments(&self) -> Vec<crate::services::DownloadSegment>;
}

#[derive(Debug)]
pub struct WorkerAssignment {
    pub segment_id: u32,
    pub resume_offset: u64,
    pub end_offset: u64,
}
