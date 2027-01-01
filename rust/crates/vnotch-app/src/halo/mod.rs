//! Halo's features inside the notch: a background runtime and the notch page that shows it.
#![allow(
    clippy::pedantic,
    reason = "Bridges Halo's own crates, which follow their own lint profile"
)]
pub mod ai;
pub mod dock;
pub mod idle;
pub mod keys;
mod layer;
pub mod notes;
mod now_playing;
mod overlays;
pub mod page;
pub mod playlists;
mod playlists_page;
#[cfg(test)]
mod preview;
pub mod recording;
pub mod rest;
pub mod runtime;
mod sections;
pub mod shortcuts;
mod stack;
pub mod tools;
