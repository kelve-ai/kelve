//! Everything in kelve that's pure: the hook for each agent and what the
//! session log keeps, a trace and its reduction, what an agent decided and
//! checks of it, the person's persona and choosing its rules at a moment,
//! turning an answer into rules, comparing, what agents and kelve's model
//! are told for each job, the runs comparing is built on, secret stripping
//! and fencing, versions and checksums for updating, and the shapes the API
//! sends. No IO, and nothing panics on bad input.

pub mod change;
pub mod code;
pub mod compare;
pub mod decisions;
pub mod expand;
pub mod fence;
pub mod flow;
pub mod hook;
pub mod instructions;
pub mod md;
pub mod model;
pub mod persona;
pub mod problems;
pub mod redact;
pub mod said;
pub mod skills;
pub mod task;
pub mod text;
pub mod time;
pub mod trace;
pub mod update;
pub mod views;
pub mod world;

pub use time::Timestamp;
