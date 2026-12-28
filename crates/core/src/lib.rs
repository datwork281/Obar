//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod aura;
pub mod backup;
pub mod bt;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod desktops;
pub mod drawn;
pub mod edit;
pub mod families;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod jump;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod names;
pub mod opened;
pub mod peek;
pub mod phone;
pub mod player;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod start_layout;
pub mod songs;
pub mod spotify;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod thumbs;
pub mod toast;
pub mod tray_menu;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Obar";
