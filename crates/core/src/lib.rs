//! Everything in kelve that's pure: the flow language, tasks and the world
//! a flow runs in; every coding agent kelve works with, what its hook
//! reads and the session log keeps of each event, a session's events as
//! kelve reads them, kelve's vocabulary of moments and the shell commands
//! that make some of them, making lines from a flow, matching what's said
//! by meaning with the one small model built in and the examples it's
//! matched on, the person's persona and choosing its records at a moment,
//! what kelve's model is sent and how its answers are read, secret
//! stripping and fencing, versions and checksums for updating, and the
//! shapes the API sends. No IO, and nothing panics on bad input.

pub mod agents;
pub mod character;
pub mod command;
pub mod embed;
pub mod examples;
pub mod fence;
pub mod flow;
pub mod followed;
pub mod hook;
pub mod instructions;
pub mod learn;
pub mod line;
pub mod matching;
pub mod model;
pub mod moments;
pub mod persona;
pub mod problems;
pub mod redact;
pub mod sandbox;
pub mod session;
pub mod task;
pub mod text;
pub mod time;
pub mod tree;
pub mod tries;
pub mod update;
pub mod views;
pub mod world;
pub mod zip;

pub use time::Timestamp;
