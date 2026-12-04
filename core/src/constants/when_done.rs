use crate::define_code_value_enum;

define_code_value_enum! {
    /// What to do once every download has finished (after a scheduled start).
    #[derive(Default)]
    pub enum WhenDone(i32, &'static str) {
        #[default]
        Nothing(0, "Do nothing"),
        ExitApp(1, "Exit 1nternet Downloader"),
        Sleep(2, "Put the computer to sleep"),
        ShutDown(3, "Shut down the computer"),
    }
}
