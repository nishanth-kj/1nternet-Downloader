use crate::config::{LinkGrabberSettings, PackagizerRule};

/// Link Grabber: collect links, check them, group them into packages, then add them.
pub trait LinkGrabberServiceTrait: Send + Sync {
    /// Package name for a file: the name without extension and part numbers, so
    /// "movie.part1.rar" and "movie.part2.rar" land in "movie".
    fn package_name(&self, filename: &str) -> String;
    /// True when a link matches one of the link filter patterns (it is left out).
    fn is_filtered(&self, url: &str, settings: &LinkGrabberSettings) -> bool;
    /// The first packagizer rule whose pattern matches the file name.
    fn rule_for<'a>(&self, filename: &str, settings: &'a LinkGrabberSettings) -> Option<&'a PackagizerRule>;
    /// Links (and optional folder / package) from a .crawljob or plain text file.
    fn parse_container(&self, text: &str) -> Vec<String>;
}
