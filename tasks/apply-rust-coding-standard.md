# Bring the Rust port to the maintainer's Rust coding standard

**Status:** in progress
**Priority:** 3 **Difficulty:** 4
**Created:** 2026-12-13 (William Emerison Six <billsix@gmail.com>)

## BLUF

Audit `rust/` (5,739 lines in 19 files) against the maintainer's Rust coding standard
(`tasks/reference/rust-coding-standard.md` in github.com/billsix/runClaudeInContainer) and close
the gaps. Done = every item below is fixed or opted out with a logged reason, the lint-checkable
rules are gates in the workspace's lint table, and `make check`, `make c-smoke` and the fixture
measurement still pass with byte-identical output.

## Context (read first)

- The standard splits (a) what rustfmt, clippy and rustc enforce from (b) judgment calls. Tier (a)
  is already gated by `make check` (fmt --check, clippy `-D warnings`), but with default lints only.
- The maintainer asked for this sweep and the repo is theirs, so the standard's whole-project scope
  applies ("a repo I maintain: sweeping the whole file or project is welcome").
- The discovery scripts and their snapshots are in `tasks/adhoc/apply-rust-coding-standard/`:
  `lint-worklist.sh` (clippy and rustc with the standard's lints switched on, run in the
  container), `discover.sh` (ripgrep for the review-only rules), `single_use_lets.py` and
  `one_caller_fns.py` (heuristic worklists for the Locals rules; every hit reviewed by hand).
- Output must not change: the four passing fixtures, `tests/sweep.rs`, `tests/english.rs` and the
  `10_aeneid` count (3,194, via
  `tasks/adhoc/port-ada-to-rust-core-library-and-cli/measure-10-aeneid.sh`) are the regression
  checks.

## Gaps found (2026-12-13), and what to do about each

Tier (a), build configuration:

1. **No `rustfmt.toml`.** Add one at `rust/` with `max_width = 100`. The other keys the standard
   names (`imports_granularity`, `format_macro_matchers`, `hex_literal_case`) are unstable: the
   stable rustfmt 1.10 in the image warns and ignores them, so they are left out.
2. **No MSRV.** Add `rust-version` to `[workspace.package]`.
3. **No crate-level lint gates.** Add a `[workspace.lints]` table: rustc `missing_docs`,
   `unsafe_op_in_unsafe_fn`, `rust_2018_idioms`; clippy `undocumented_unsafe_blocks`,
   `missing_errors_doc`, `missing_panics_doc`, `must_use_candidate`, `unwrap_used`. Switched on
   today they report: 8 unsafe operations in `unsafe fn`s without an `unsafe` block (`cabi.rs`),
   4 `unsafe` blocks without `// SAFETY:` (3 in `cabi.rs` tests, 1 in `format.rs`), 10 missing
   `# Errors` sections, 1 missing `# Panics`, 18 `#[must_use]` candidates, 34 `unwrap()` calls
   (tests and doctests), 7 elided lifetimes (`Cursor<'_>`-style), 1 undocumented enum variant.

Tier (b), judgment:

4. **`unsafe` with no need for it.** `format::voice_blank` edits a `&mut str` through
   `as_bytes_mut`; a safe `String::replace_range` does the same.
5. **Annotate every binding:** 80 `let`s without a type (`data/unannotated-lets.txt`), 3 typed
   by turbofish instead of at the binding, and closures whose parameter types are not obvious.
6. **Locals rule 1 (inline a value used once):** 119 heuristic candidates
   (`data/single-use-lets.txt`); each to be inlined unless one of the standard's exceptions
   applies (several lines, an owner a later borrow needs, a test's named input or expectation).
7. **Locals rule 4 (nest a one-caller helper):** 40 private one-caller functions
   (`data/one-caller-fns.txt`).
8. **Shadowing an unrelated value:** `form` in `format.rs` (2 sites).
9. **Error handling in the CLI:** `main` discards every write error with `let _ =`.
10. **Error strategy not stated** in `CLAUDE.md`.
11. **Borrow over clone:** `format_word`'s blocks copy every parse's stem and inflection, and
    `format_inflection` gets a rebuilt `ParseRecord`; meanings are cloned to be compared.
12. **Standard traits:** `EnglishIndex::from_records` is a value conversion without a `From`
    impl; `addons::AddonKind::from_token` is a bespoke parse.

Checked and clean: no `get_` prefixes, no `for_each`, no `+` string chains, no `&Vec`/`&String`
parameters, glob imports only as `use super::*;` in test modules (permitted), no bool-literal
arguments outside a test closure.

## Decisions

(Taken under the maintainer's "use your discretion" for this task, 2026-12-13.)

- **MSRV = 1.99**, the toolchain in the image and the only one the code is tested on. A lower
  version would be a guess.
- **Lints live in `[workspace.lints]`** in `rust/Cargo.toml` with `[lints] workspace = true` in
  each crate, not `#![deny]` attributes per crate root: one place to read them.
- **Errors stay hand-written and dependency-free.** The library returns its own `DataError`
  (and `std::io::Error` from `Db::load_from_dir`); the crate has no dependencies, by the same
  choice that made its JSON hand-written. `thiserror`/`anyhow` would add the first two.
  `CLAUDE.md` records the strategy. `DataError` gets no `#[non_exhaustive]`: it is used inside
  one repository, not across team boundaries.
- **Helpers that port a named Ada subprogram follow the Ada's nesting.** The port is checked
  against the Ada by reading the two side by side, so `Allowed_Stem`, `Weed`, `Weed_All`,
  `Extract_Words`, `Subtract_Suffix`, `Dictionary_Form`'s per-part bodies and the like stay
  module-level functions named for their Ada subprogram, as the Ada has them as separate
  subprograms. Where the Ada nests a helper (`Compare` and `"<"` inside `Order_Parse_Array`),
  the Rust nests it too. Helpers with no Ada counterpart are nested per rule 4 unless they are
  dispatch arms (the per-part `*_morph` and `dict_form_*` functions are one arm each of a
  `match`, which the standard keeps at module level).
- **Modules keep their names.** The "name the file after its primary item" rule would rename
  `engine.rs`/`format.rs`/`session.rs`; the modules are named for the program phase they port,
  which is how the task docs, `CLAUDE.md` and the Ada mapping refer to them.
- **`Db::from_sources` stays:** it builds a database from four texts, a constructor rather than a
  value conversion.
