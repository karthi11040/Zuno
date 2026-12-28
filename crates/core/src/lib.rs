//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod lyrics;
pub mod notes;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;
pub mod zones;

pub use zuno_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Zuno";
/// Where one can thank the maker; the About page offers it once there is an address.
pub const COFFEE: Option<&str> = Some("https://buymeacoffee.com/karthiii_11");
