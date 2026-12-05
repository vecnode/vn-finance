//! vn-finance's interface: the theme, the widgets, the icons and the ten pages.
//!
//! This crate draws and returns what it wants done; it never touches the vault. The
//! loop is the browser panel's best property turned into a type: every write produces
//! a new model and the window redraws from it whole, rather than patching what it
//! hopes changed.

#![warn(missing_docs)]
#![forbid(unsafe_code)]
#![allow(unreachable_pub)]

pub mod app;
pub mod brand;
pub mod pages;
pub mod session;

// The theme, the widget vocabulary and the icon set are the suite's, not this
// application's. Re-exporting them keeps every existing `crate::theme::…`,
// `crate::widgets::…` and `crate::icons::…` path resolving to `vn_ui`, so the pages did
// not have to learn three new paths in a port that is otherwise about deletion.
pub use vn_ui::{icons, theme, widgets};

pub use app::App;
pub use brand::BRAND;
pub use session::Session;
