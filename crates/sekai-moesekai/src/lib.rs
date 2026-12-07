//! Asset forms of this game for the Moesekai site and its viewers, and the storage view.

#[cfg(feature = "costume")]
pub mod costume;
#[cfg(feature = "episode")]
pub mod episode;
#[cfg(any(feature = "episode", feature = "virtual-live", feature = "music-video"))]
mod graph;
#[cfg(feature = "music-video")]
pub mod music_video;
#[cfg(feature = "music-video")]
pub mod music_video_effect;
#[cfg(feature = "music-video")]
pub mod music_video_stage;
pub mod roots;
#[cfg(feature = "scenario")]
pub mod scenario;
#[cfg(feature = "episode")]
pub mod scenario_prefab;
#[cfg(feature = "storage-view")]
pub mod storage_view;
#[cfg(feature = "episode")]
pub mod story_data;
#[cfg(feature = "virtual-live")]
pub mod virtual_live;
