use crate::define_code_value_enum;

define_code_value_enum! {
    /// What video-site downloads are saved as (Options › Advanced).
    #[derive(Default)]
    pub enum VideoFormat(i32, &'static str) {
        #[default]
        Mp4(0, "MP4 video"),
        Mkv(1, "MKV video"),
        Webm(2, "WebM video"),
        AudioM4a(3, "Audio only (M4A)"),
        AudioMp3(4, "Audio only (MP3)"),
        AudioOpus(5, "Audio only (Opus)"),
    }
}
