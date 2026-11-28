use crate::define_code_value_enum;

define_code_value_enum! {
    /// Rule for a new download whose file name already exists.
    #[derive(Default)]
    pub enum FileExistsAction(i32, &'static str) {
        /// Save as "name (1).ext", "name (2).ext", …
        #[default]
        Rename(0, "Save with a new name (1), (2)…"),
        Overwrite(1, "Overwrite the old file"),
    }
}
