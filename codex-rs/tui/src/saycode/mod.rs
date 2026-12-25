//! SayCode's own look (PATCHES.md #14). Everything here is SayCode's; upstream files only call into it.
//!
//! What is shown comes from the engine's events and from small files the companion writes. Missing data shows nothing.

pub(crate) mod light;
pub(crate) mod live;
pub(crate) mod look;
pub(crate) mod proof;
pub(crate) mod question;
pub(crate) mod rewind;
pub(crate) mod track;

#[cfg(test)]
#[path = "saycode_tests.rs"]
mod tests;
