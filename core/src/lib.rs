//! RustGet core: everything except the window.

pub mod bridge;
pub mod clipboard;
pub mod extension;
pub mod http_dl;
pub mod manager;
pub mod portable;
pub mod probe;
pub mod types;
pub mod update;
pub mod util;
pub mod ytdlp;

#[cfg(feature = "torrent")]
pub mod torrent;

pub use manager::Manager;
pub use types::*;
