
/// Shared download bandwidth limit and the byte log used by the download quota.
pub trait RateLimiterServiceTrait: Send + Sync {
    /// Sets the limit in bytes per second (0 = no limit).
    fn set_limit(&self, bytes_per_sec: u64);
    fn limit(&self) -> u64;
    /// Bytes downloaded within the last `window`.
    fn bytes_within(&self, window: std::time::Duration) -> u64;
    /// Waits until `bytes` may be written under the current limit.
    fn acquire(&'static self, bytes: usize) -> impl std::future::Future<Output = ()> + Send;
}
