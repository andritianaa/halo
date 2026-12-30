//! Halo's features inside the notch: a background runtime and the notch page that shows it.
#![allow(
    clippy::pedantic,
    reason = "Bridges Halo's own crates, which follow their own lint profile"
)]
pub mod dock;
mod layer;
pub mod notes;
mod overlays;
pub mod page;
#[cfg(test)]
mod preview;
pub mod runtime;
mod sections;
pub mod shortcuts;
pub mod tools;
