use crate::define_code_value_enum;

define_code_value_enum! {
    /// Category picked next to the torrent search box.
    #[derive(Default)]
    pub enum SearchCategory(i32, &'static str) {
        #[default]
        All(0, "All categories"),
        Movies(1, "Movies"),
        Tv(2, "TV shows"),
        Music(3, "Music"),
        Games(4, "Games"),
        Anime(5, "Anime"),
        Software(6, "Software"),
        Pictures(7, "Pictures"),
        Books(8, "Books"),
    }
}

impl SearchCategory {
    /// Key used in plugin files' "categories" maps ("all", "movies", "tv", …).
    pub fn key(self) -> &'static str {
        match self {
            SearchCategory::All => "all",
            SearchCategory::Movies => "movies",
            SearchCategory::Tv => "tv",
            SearchCategory::Music => "music",
            SearchCategory::Games => "games",
            SearchCategory::Anime => "anime",
            SearchCategory::Software => "software",
            SearchCategory::Pictures => "pictures",
            SearchCategory::Books => "books",
        }
    }
}
