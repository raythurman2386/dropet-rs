//! `dropet-core`: the headless brain of dropet.
//!
//! * [`pet`] — deterministic care simulation, growth gates, save format.
//! * [`blood`] — the eleven blood types, weights, rolls and parse helpers.
//! * [`rt`] — the shared action/runtime layer, toasts and sound-effect event bits.
//! * [`fx`] — the transient animation anchors shared with the renderer.
//! * [`demo`] — the scripted 48 s showcase timeline.
//!
//! Nothing here does I/O, touches a clock, or depends on a renderer. Hosts pass wall
//! times in and decide how to present state, animation effects and sound bits.

pub mod blood;
pub mod demo;
pub mod fx;
pub mod pet;
pub mod rt;

pub use blood::*;
pub use fx::*;
pub use pet::*;
pub use rt::*;
