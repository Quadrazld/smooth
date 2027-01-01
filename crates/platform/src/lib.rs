//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod aeri;
pub mod agents;
pub mod ambient;
pub mod apps;
pub mod ask;
pub mod audio;
pub mod badges;
pub mod clients;
pub mod clipboard;
mod counters;
pub mod discord;
pub mod door;
pub mod downloads;
pub mod drives;
mod dtls;
pub mod files;
pub mod ghub;
pub mod govee;
pub mod gpu;
pub mod hid;
pub mod hue;
pub mod image;
pub mod jumplist;
pub mod keys;
pub mod logon;
pub mod media;
pub mod net;
pub mod night;
pub mod notify;
pub mod ocr;
pub mod power;
pub mod privacy;
pub mod remote;
pub mod seal;
pub mod share;
pub mod sqlite;
pub mod stats;
pub mod tabs;
pub mod taskbar;
mod tls;
pub mod tray;
pub mod util;
pub mod vault;
pub mod wallpaper;
pub mod web;
pub mod wins;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
