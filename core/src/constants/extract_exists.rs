use crate::define_code_value_enum;

define_code_value_enum! {
    /// What extraction does with a file that already exists.
    #[derive(Default)]
    pub enum ExtractExists(i32, &'static str) {
        #[default]
        Overwrite(0, "Overwrite"),
        Skip(1, "Keep the old file"),
        Rename(2, "Keep both (rename)"),
    }
}
