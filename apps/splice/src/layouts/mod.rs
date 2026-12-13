//! Speaker layouts: built-in presets plus layouts the user designs and saves.

mod designer;
pub mod map;
mod menu;
mod store;

pub use designer::{LayoutDesigner, Target};
pub use menu::{menu, Pick};
pub use store::{display_name, remove_user, save_user, user_layouts};
