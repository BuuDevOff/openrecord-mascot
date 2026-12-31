//! A mascot at its desk, as a source of an OpenRecord scene. It types when
//! you type, moves its mouse when you move yours, takes a gamepad when you
//! take one, and falls asleep when you leave.
//!
//! - [`app`] is the conversation with OpenRecord;
//! - [`input`] turns a key into a side of the keyboard, and forgets it;
//! - [`motion`] turns what happened into a pose that moves smoothly;
//! - [`skin`] reads and checks a skin;
//! - [`rig`] draws a pose with it, [`blit`] puts each part in its place;
//! - [`settings`] is what the user can set.

pub mod app;
pub mod blit;
pub mod color;
pub mod input;
pub mod motion;
pub mod rig;
pub mod settings;
pub mod skin;
