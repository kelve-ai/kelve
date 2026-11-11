//! Everything in kelve that's pure: skills and their parts, the debrief and
//! when one is due, learning from what the person corrected, your agent's
//! character, the hook for each agent, what the person knows already, what
//! agents are told for each job, secret stripping and fencing,
//! versions and checksums for updating, and the shapes the API sends. No
//! IO, and nothing panics on bad input.

pub mod character;
pub mod code;
pub mod compare;
pub mod covered;
pub mod debrief;
pub mod decisions;
pub mod due;
pub mod expand;
pub mod fence;
pub mod first_skill;
pub mod hook;
pub mod hosted;
pub mod instructions;
pub mod learn;
pub mod md;
pub mod model;
pub mod names;
pub mod own;
pub mod persona;
pub mod problems;
pub mod questions;
pub mod redact;
pub mod skills;
pub mod spec;
pub mod text;
pub mod time;
pub mod trace;
pub mod update;
pub mod views;

pub use time::Timestamp;
