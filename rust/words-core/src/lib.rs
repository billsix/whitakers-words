//! `words-core` — a Rust reimplementation of the engine of Whitaker's WORDS, a
//! Latin dictionary and inflectional-morphology analyzer originally written in
//! Ada by Col. William Whitaker.
//!
//! The crate parses the shipped plain-text data files (`INFLECTS.LAT`,
//! `DICTLINE.GEN`, `UNIQUES.LAT`, `ADDONS.LAT`) directly and builds its own
//! in-memory indexes; it ignores the Ada `Direct_IO` binary pipeline. The public
//! surface is a Rust library today; a C ABI (step 9 of the port plan) will wrap
//! it later.
//!
//! See `tasks/port-ada-to-rust-core-library-and-cli.md` in the repository for the
//! port plan and the byte-parity acceptance strategy.

pub mod cabi;
pub mod data;
pub mod engine;
pub mod format;
pub mod records;
pub mod types;
