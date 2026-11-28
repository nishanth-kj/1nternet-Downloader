use crate::define_code_value_enum;

define_code_value_enum! {
    /// Order in which queued downloads start (higher first).
    #[derive(Default, PartialOrd, Ord)]
    pub enum Priority(i32, &'static str) {
        Low(0, "Low"),
        #[default]
        Normal(1, "Normal"),
        High(2, "High"),
    }
}
