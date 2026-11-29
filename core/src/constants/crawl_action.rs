use crate::define_code_value_enum;

define_code_value_enum! {
    /// What a Link Grabber crawler rule does with matching links.
    #[derive(Default)]
    pub enum CrawlAction(i32, &'static str) {
        /// Open the page and take the file links on it.
        #[default]
        DeepScan(0, "Take the files linked on the page"),
        Skip(1, "Leave the link out"),
    }
}
