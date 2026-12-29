//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod aeri;
pub mod agents;
pub mod battery;
pub mod bubble;
pub mod cache;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod diary;
pub mod discord;
pub mod door;
pub mod edit;
pub mod feeds;
pub mod ghub;
pub mod govee;
pub mod gzip;
pub mod hue;
pub mod i18n;
pub mod ics;
pub mod jumplist;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod night;
pub mod payments;
pub mod queue;
pub mod quickadd;
pub mod rates;
pub mod release;
pub mod removal;
pub mod roman;
pub mod search;
pub mod shutdown;
pub mod song;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod tint;
pub mod toast;
pub mod traffic;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
