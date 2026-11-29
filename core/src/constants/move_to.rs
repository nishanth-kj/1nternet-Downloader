use crate::define_code_value_enum;

define_code_value_enum! {
    /// Where Move puts the selected downloads in the queue.
    #[derive(Default)]
    pub enum MoveTo(i32, &'static str) {
        #[default]
        Up(0, "Move up"),
        Down(1, "Move down"),
        Top(2, "Move to top"),
        Bottom(3, "Move to bottom"),
    }
}
