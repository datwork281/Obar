//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod alerts;
pub mod appear;
pub mod aura;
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
pub mod night;
pub mod opened;
pub mod peek;
pub mod phone;
pub mod places;
pub mod player;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod secrets;
pub mod start_layout;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod thumbs;
pub mod toast;
pub mod tray_menu;
pub mod tuck;
pub mod undo;
pub mod units;
pub mod watch;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Obar";
