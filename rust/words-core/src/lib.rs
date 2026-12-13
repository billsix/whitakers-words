//! `words-core` — a Rust reimplementation of the engine of Whitaker's WORDS, a
//! Latin dictionary and inflectional-morphology analyzer originally written in
//! Ada by Col. William Whitaker.
//!
//! The crate parses the shipped plain-text data files (`INFLECTS.LAT`,
//! `DICTLINE.GEN`, `UNIQUES.LAT`, `ADDONS.LAT`) directly and builds its own
//! in-memory indexes; it ignores the Ada `Direct_IO` binary pipeline. The public
//! surface is a Rust library plus a C ABI ([`cabi`]); [`session`] reproduces the
//! interactive `words` program.
//!
//! Load the data once, then analyze words:
//!
//! ```
//! use words_core::engine::{self, Db};
//! use words_core::session;
//!
//! let db: Db = Db::load_from_dir(&engine::find_datadir()).expect("the data files");
//! let text: String = session::render_word(&db, "amat");
//! assert!(text.starts_with("am.at                V      1 1 PRES ACTIVE  IND 3 S"));
//! assert!(text.contains("amo, amare, amavi, amatus  V (1st)"));
//! ```
//!
//! See `tasks/port-ada-to-rust-core-library-and-cli.md` in the repository for the
//! port plan and the byte-parity acceptance strategy.

pub mod cabi;
pub mod data;
pub mod engine;
pub mod english;
pub mod format;
pub mod records;
pub mod session;
pub mod sweep;
pub mod types;
