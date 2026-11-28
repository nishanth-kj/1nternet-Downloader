
/// Service trait defining speed calculation contract
pub trait SpeedMeterServiceTrait: Send + Sync {
    fn update(&mut self, current_bytes: u64) -> f64;
}
