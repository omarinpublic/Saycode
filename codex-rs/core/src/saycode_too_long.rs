//! SayCode patch (PATCHES.md #23): a conversation the server calls too long is shortened, and the work goes on.
//!
//! The request for a summary is as long as the conversation, so it is refused too. Upstream then leaves out one old
//! item per try, which is hundreds of requests in a long chat, and at the end gives up: the chat is dead. Here the
//! pieces grow, and when the summary is still refused the chat goes on without one.

/// Refused this often, the summary is given up.
pub(crate) const MAX_REFUSALS: usize = 8;

/// Stands where the summary would be. The person's own messages are kept beside it.
pub(crate) const LEFT_OUT: &str = "The earlier steps of this conversation were too long to keep or to summarise, and are left out. The person's own messages are kept. Before you go on, look at the files and at the state of the project to see what is already done. Do not start over, and do not ask the person to repeat anything.";

/// How many of the oldest items to leave out after refusal number `refused` (from 1) of a request with `items` items.
/// The first two are upstream's single steps: a conversation that is only just too long loses almost nothing.
pub(crate) fn leave_out(refused: usize, items: usize) -> usize {
    if refused <= 2 { 1 } else { (items / 4).max(1) }
}

#[cfg(test)]
#[path = "saycode_too_long_tests.rs"]
mod tests;
