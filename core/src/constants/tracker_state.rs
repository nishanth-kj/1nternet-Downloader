use crate::define_code_value_enum;

define_code_value_enum! {
    /// Announce state of a torrent tracker (codes match `cpp/torrent_c_api.h`).
    pub enum TrackerState(i32, &'static str) {
        NotContacted(0, "Not contacted"),
        Working(1, "Working"),
        Updating(2, "Updating"),
        Error(3, "Error"),
    }
}
