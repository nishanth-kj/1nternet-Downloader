//! Implementations of the service traits: `<name>_service_impl.rs` holds `<Name>ServiceImpl`.

pub mod dash_service_impl;
pub mod download_service_impl;
pub mod fast_ops_service_impl;
pub mod hls_service_impl;
pub mod ipc_service_impl;
pub mod network_service_impl;
pub mod platform_service_impl;
pub mod queue_service_impl;
pub mod rate_limiter_service_impl;
pub mod rss_service_impl;
pub mod update_service_impl;
pub mod web_ui_service_impl;
pub mod scheduler_service_impl;
pub mod secret_service_impl;
pub mod speed_meter_service_impl;
pub mod stats_service_impl;
pub mod torrent_service_impl;

pub use dash_service_impl::*;
pub use download_service_impl::*;
pub use fast_ops_service_impl::*;
pub use hls_service_impl::*;
pub use ipc_service_impl::*;
pub use network_service_impl::*;
pub use platform_service_impl::*;
pub use queue_service_impl::*;
pub use rate_limiter_service_impl::*;
pub use rss_service_impl::*;
pub use update_service_impl::*;
pub use web_ui_service_impl::*;
pub use scheduler_service_impl::*;
pub use secret_service_impl::*;
pub use speed_meter_service_impl::*;
pub use stats_service_impl::*;
pub use torrent_service_impl::*;
