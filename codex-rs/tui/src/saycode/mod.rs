//! SayCode's own look (PATCHES.md #14). Everything here is SayCode's; upstream files only call into it.
//!
//! What is shown comes from the engine's events and from small files the companion writes. Missing data shows nothing.

#[cfg(any(target_os = "windows", test))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) mod fence;
pub(crate) mod home;
pub(crate) mod light;
pub(crate) mod live;
pub(crate) mod look;
pub(crate) mod page;
pub(crate) mod proof;
pub(crate) mod question;
pub(crate) mod rewind;
pub(crate) mod track;

#[cfg(test)]
#[path = "saycode_tests.rs"]
mod tests;
