//! The policy engine as a LIBRARY, so another program can ask it in-process instead of starting
//! it or calling the port.
//!
//! ```text
//!     use policy_engine::Engine;
//!     let engine = Engine::open()?;
//!     let hits = policy_engine::answer::find(&engine, "third party how to find", 5);
//! ```
//!
//! Everything the binary does is here; `main.rs` is only the command line. The behaviour of the
//! seven commands is unchanged: the cards are read, never written; no model, no network, no AI.
//! Every quote printed is the card's line with its page; everything of ours is labelled "(ours)".

pub mod answer;
pub mod books;
pub mod card;
pub mod db;
pub mod fails;
pub mod gate;
pub mod group;
pub mod index;
pub mod json;
pub mod search;
pub mod server;

#[cfg(test)]
mod suite;

pub use index::Engine;
