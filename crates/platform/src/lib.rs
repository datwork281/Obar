//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod apps;
pub mod audio;
pub mod clipboard;
pub mod desktops;
pub mod everything;
pub mod files;
pub mod flight;
pub mod image;
pub mod jump;
pub mod keys;
pub mod layouts;
pub mod marks;
pub mod media;
pub mod names;
pub mod net;
pub mod notify;
pub mod phone;
pub mod popups;
pub mod power;
pub mod privacy;
pub mod read;
pub mod reply;
mod shot;
pub mod songs;
pub mod spotify;
pub mod sqlite;
pub mod stats;
pub mod taskbar;
pub mod tray;
pub mod under;
pub mod util;
pub mod wallpaper;
pub mod web;
pub mod wins;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
