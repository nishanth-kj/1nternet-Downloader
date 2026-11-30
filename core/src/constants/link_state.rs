use crate::define_code_value_enum;

define_code_value_enum! {
    /// Whether a link answered when the Link Grabber checked it.
    pub enum LinkState(i32, &'static str) {
        Online(0, "online"),
        Offline(1, "offline"),
        /// Not an http(s) link (e.g. a magnet) or the check didn't finish.
        Unknown(2, "not checked"),
    }
}
