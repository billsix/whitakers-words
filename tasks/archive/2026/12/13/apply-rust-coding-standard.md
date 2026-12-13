# Bring the Rust port to the maintainer's Rust coding standard

**Status:** done, 2026-12-13 (William Emerison Six <billsix@gmail.com> asked for it and
left the calls to discretion; every decision is logged below)

The sweep audited `rust/` (5,739 lines in 19 files) against the maintainer's Rust coding
standard (`tasks/reference/rust-coding-standard.md` in
github.com/billsix/runClaudeInContainer) and closed the gaps. The lint-checkable rules
are now gates in `rust/Cargo.toml`, and the standing conventions are in `CLAUDE.md`
("Rust style", "Error strategy (Rust)", the Ada-nesting rule). Output did not change:
the master and swept `words` CLIs gave byte-identical output on all five fixture inputs,
`10_aeneid` included.

## What the audit found and what was done

Discovery used the scripts in `tasks/adhoc/apply-rust-coding-standard/` (removed when
the task was archived; they are in commit a8a5c9f). `lint-worklist.sh` ran clippy with
the standard's lints on, `discover.sh` ran ripgrep for the review-only rules, and two
heuristic finders handled the Locals rules. Their `data/` snapshots were the
before-state.

Tier (a), build configuration:

1. **`rust/rustfmt.toml`** added with `max_width = 100`. The standard's other keys
   (`imports_granularity`, `format_macro_matchers`, `hex_literal_case`) are unstable;
   the image's stable rustfmt ignores them with a warning, so they were left out.
2. **MSRV** `rust-version = "1.99"` in `[workspace.package]`, inherited by both crates.
3. **Lint gates** in `[workspace.lints]`: rustc `missing_docs`,
   `unsafe_op_in_unsafe_fn`, `rust_2018_idioms`; clippy `undocumented_unsafe_blocks`,
   `missing_errors_doc`, `missing_panics_doc`, `must_use_candidate`, `unwrap_used`.
   These lints reported 83 sites before the sweep and 0 after. The sites were:
   - every unsafe op in `cabi.rs` wrapped in an `unsafe {}` block with a `// SAFETY:`
     comment;
   - `# Errors` / `# Panics` sections added;
   - `#[must_use]` on the pure public functions;
   - `expect` (with the invariant) in place of `unwrap` in tests and doctests;
   - `'_` written on elided lifetimes;
   - every enum variant documented (the `latin_enum!` macro writes "The Ada `TOKEN`.").

Tier (b), judgment:

04. **`unsafe` removed from `format.rs`.** `voice_blank` now uses
    `String::replace_range`.
05. **Bindings annotated.** All 80 unannotated `let`s and the 3 turbofish lets got a
    type at the binding. Closure parameters are typed. A closure binding cannot carry a
    type, so the 10 closure `let`s that remain have typed parameters and an inferred
    return.
06. **Single-use lets: 119 heuristic hits → 45.** The 45 are the standard's exceptions:
    - values that span several lines (`only_one_stem`, `special`, `bare_imperative`, …);
    - owners a later borrow needs (the `CString`s in the C-ABI tests);
    - reads before a move (`is_addon` in the old `group`);
    - test inputs and expectations that carry information.
07. **One-caller helpers: 40 → 21.**
    - Nested in their caller: `push_analysis`, `extract_words_body`, `format_inflection`
      (with `voice_blank` inside it), `format_form`, `pronoun_kind`, `is_fix`,
      `local_less`, `local_equ`, `compare`, `gender_le`, and the suffix-token helpers
      (now `SuffixData::parse`).
    - Inlined: `is_blank`, `strip_comment`, `next_decn`, `verb_kind_in_gen_perfdef`,
      `format_meaning`, `features_of`.
    - Merged: `root_key_ok` and the two inline stem-key tests in `reduce`/`apply_suffix`
      became one `key_matches`; the three hand-built `ParseRecord` literals became
      `general_parse` and `addon_parse` (two callers each).
    - The duplicated `is_skippable` in `addons.rs`/`uniques.rs` became one
      `data::record_lines`, shared by two callers.
    - The 21 that stay at module level each port a named Ada subprogram (decision
      below): `Allowed_Stem`, `Weed`, `Weed_All`, `Extract_Words`, `List_Unknowns`,
      `Part_Entry_IO.Get`, `Quality_Record_IO.Get`/`Put`, the `*_From_Key` functions.
    - Others are dispatch arms (the `*_morph` and `dict_form_*` functions).
    - `slice_range` belongs to the `at`/`put` 1-based-indexing kit with three users.
    - `analyses_to_json` names the C ABI's serialization phase.
08. **Shadowing.** `add_up`/`add_to` in `dictionary_form` became nested functions, so
    their `form` parameter no longer shadows the local through a closure.
09. **CLI errors.** `main` returns `ExitCode` from a nested `run` that propagates write
    errors with `?`. A closed stdout (`BrokenPipe`) exits 0 quietly; any other write
    error is printed and exits 1.
10. **Error strategy** stated in `CLAUDE.md`.
11. **Borrow over clone.**
    - `format_word`'s `Block` borrows a slice of the parse array instead of copying
      every stem and inflection.
    - `format_inflection` gets the original `ParseRecord`, not a rebuilt one.
    - Meanings are compared as `&str`.
    - The blocks compare only stem and inflection, as before.
12. **Standard traits.**
    - `impl FromStr for AddonKind` replaces `from_token`.
    - `impl From<Vec<EwdsRecord>> for EnglishIndex` pairs with `from_records`.
    - The `latin_enum!` types derive `Default` with `#[default]`, and `ord` is the
      `const` discriminant cast.

Found during the sweep and fixed with it:

- **Function imports were not module-qualified** in 16 places (the standard imports
  types unqualified, functions through their module). The audit's checklist missed this
  rule; now `engine::find_datadir`, `sweep::list_sweep`, `format::dictionary_form` and
  the like.
- **Type paths spelled `crate::types::X`** inline in
  `engine.rs`/`format.rs`/`records.rs` were imported instead.
- **A stale module doc.** The `engine` module said suffix application was not yet
  ported; it is.
- **`find_datadir`** was duplicated in `cabi.rs` and the CLI. There is now one public
  `words_core::engine::find_datadir`, which the C ABI, the CLI and every integration
  test use. As a result, `words_db_open(NULL)` now also honors
  `WHITAKERS_WORDS_DATADIR`, and `words.h` says so.

Checked and already clean:

- no `get_` prefixes, no `for_each`, no `+` string chains;
- no `&Vec`/`&String` parameters;
- glob imports only as `use super::*;` in test modules;
- no bool-literal arguments outside a test closure.

## Decisions

(Taken under the maintainer's "use your discretion", 2026-12-13.)

- **MSRV = 1.99**, the toolchain in the image and the only one the code is tested on. A
  lower version would be a guess.
- **Lints live in `[workspace.lints]`** in `rust/Cargo.toml`, with
  `[lints] workspace = true` in each crate, not as `#![deny]` attributes per crate root,
  so there is one place to read them. `make check`'s `-D warnings` makes them errors.
- **Errors stay hand-written and dependency-free** (`DataError`, plus `io::Error` from
  `Db::load_from_dir`). The crate has no dependencies, by the same choice that made its
  JSON hand-written, and `thiserror`/`anyhow` would be the first two. `DataError` gets
  no `#[non_exhaustive]`: it is used inside one repository, not across team boundaries.
- **Helpers that port a named Ada subprogram follow the Ada's nesting.** The port is
  checked against the Ada by reading the two side by side, so a helper the Ada has as a
  separate subprogram stays a module-level function named for it. One the Ada nests
  (`Compare` and `"<"` inside `Order_Parse_Array`) is nested in Rust too. Helpers with
  no Ada counterpart are nested per Locals rule 4 unless they are dispatch arms.
- **Modules keep their names.** "Name the file after its primary item" would rename
  `engine.rs`/`format.rs`/`session.rs`. The modules are named for the program phase they
  port, which is how the task docs, `CLAUDE.md` and the Ada mapping refer to them.
- **`Db::from_sources` stays**: it builds a database from four texts, a constructor
  rather than a value conversion.
- **`addons` in `Session::start` keeps its name** although used once: the value is a
  multi-line `format!` that is then padded to column 59.

## Verification

- `make check` passed: fmt, clippy `-D warnings` with the new lint table, and every test
  (18 unit, 4 data_files, 1 english, 4 fixtures, 1 sweep, 11 doctests).
- `make c-smoke` passed.
- `measure-10-aeneid.sh`: `10_aeneid` 3,194 differing lines, unchanged; 05/20/30/40
  pass.
- The CLI built from `master` and from the swept tree gave byte-identical output on all
  five fixture inputs, compared in the container with `cmp`.
