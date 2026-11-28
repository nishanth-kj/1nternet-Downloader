use crate::define_code_value_enum;

define_code_value_enum! {
    /// Download speed presets; Custom uses the limit typed in Options.
    #[derive(Default)]
    pub enum SpeedMode(i32, &'static str) {
        #[default]
        Unlimited(0, "Unlimited"),
        Medium(1, "Medium (2 MB/s)"),
        Low(2, "Low (512 KB/s)"),
        Snail(3, "Snail (64 KB/s)"),
        Custom(4, "Custom limit"),
    }
}

impl SpeedMode {
    /// Limit in KB/s for this mode (0 = no limit). `custom` is used for Custom.
    pub fn limit_kbps(self, custom: i64) -> u64 {
        match self {
            SpeedMode::Unlimited => 0,
            SpeedMode::Medium => 2048,
            SpeedMode::Low => 512,
            SpeedMode::Snail => 64,
            SpeedMode::Custom => custom.max(0) as u64,
        }
    }
}
