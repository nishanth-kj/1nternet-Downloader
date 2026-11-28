/// Download totals for the Statistics window.
pub trait StatsServiceTrait: Send + Sync {
    /// Counts bytes written by HTTP downloads.
    fn record_bytes(&self, bytes: u64);
    /// Counts one finished download (HTTP or torrent).
    fn record_completed(&self);
    fn session_bytes(&self) -> u64;
    fn all_time_bytes(&self) -> u64;
    fn session_completed(&self) -> u64;
    fn all_time_completed(&self) -> u64;
    /// Writes the all-time totals to stats.json if they changed.
    fn save(&self);
}
