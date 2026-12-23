pub mod yt;
pub mod yt_parser;
pub mod tw;
pub mod tw_parser;
pub mod vk;
pub mod vk_parser;
pub mod badges;
pub mod icon_resolve;

pub use yt::spawn_youtube_watcher;
pub use tw::spawn_twitch_watcher;
pub use vk::spawn_vk_watcher;