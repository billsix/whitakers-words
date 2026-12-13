# Make doctests the default unit test in the Rust port

**Status:** done, 2026-12-13 (William Emerison Six <billsix@gmail.com> asked for it and
left the calls to discretion; every decision is logged below)

Every module of `rust/words-core` was read against the rule in
github.com/billsix/runClaudeInContainer `tasks/reference/doctests-by-default.md`. Every
public function and method now has an example that `cargo test` runs. 15 of the 18
`#[test]` unit tests moved into doc comments; the other 3 stay for the reason below. The
crate went from 11 doctests to 44, and from 18 unit tests to 3. `rust/words` is a binary
crate and has no public items.

## What was done, per module

- **Crate root (`lib.rs`):** a quick start that loads the data and renders `amat`.
- **`data::addons`, `uniques`, `inflects`, `dict`:**
  - Each `parse` has an example, including a malformed input that errors.
  - `AddonKind`'s `FromStr` has one.
  - The parser tests became the examples on `parse_line`. Records are compared whole
    where the type allows: one noun row, one verb row, one ending-less row.
  - The `addons` module doc said suffix application was a later milestone. It now says
    the engine parses suffix lines and prefixes are not yet applied.
- **`types`:** the methods `latin_enum!` generates for every enum (`token`, `ord`,
  `Display`/`FromStr`, `Default`, `ParseEnumError`) are shown once, in the module docs,
  using `Case`. A doctest in the macro's own doc text would be copied into all 25 enums.
  The four `types` tests moved there. `Decn::new` has its own example.
- **`engine`:**
  - The examples build a four-line database with `Db::from_sources`: two
    first-declension endings, `puella`, `-que`, no uniques. They need no data files and
    run fast.
  - They cover `stem_count`, `english`, `search_english`, `word` and `analyze`.
  - The `subtract_tackon` unit test became `analyze`'s example (`puellaque`, `puella`,
    `que`), since `subtract_tackon` is private.
  - `english()` shows that the Ada `makeefil` never writes the last run, so `maiden` is
    not in this index.
  - `load_from_dir` loads the real data.
- **`format`, `session`, `sweep`:**
  - Examples run on the real data and compare against the Ada output: `amat`'s three
    lines, `zzzq`'s `UNKNOWN` line, and `gentis` trimmed with `*`.
  - The Ada pads its fixed-width fields, so the examples compare lines with trailing
    spaces removed.
  - One `Session` example walks `start`, `~E`, the two-blank exit, and input after the
    end.
- **`english`:** the examples use a two-entry dictionary (`puella`, `virgo`, as CRLF
  lines). They show `Weed` dropping `young`, the last-run rule (4 records), the rank
  order of `hits` (`virgo` first for "maiden"), and `search`'s text.
- **`records`:** `PartEntry::pos`.
- **Doc corrections found while writing examples:**
  - The `format` module and `format_word` docs said output lines were right-trimmed. The
    code keeps the Ada's trailing padding, as `CLAUDE.md` says.
  - `EnglishIndex::is_empty` is true for an index built from no records. There is no
    null record without a first run.

## Kept as plain tests

- **The three `cabi` tests** (`c_abi_round_trip`, `c_abi_search_english`,
  `c_abi_is_null_tolerant`). They exercise the `unsafe extern "C"` functions from Rust:
  ownership round-trips and null tolerance, which are internal invariants of the C
  boundary. A C reader's example is `rust/words-core/examples/c_smoke/`
  (`make c-smoke`).
- **The integration tests in `rust/words-core/tests/`** (fixtures, the sweep cases, the
  English index against `EWDSLIST.GEN`, the data-file counts). They are broad
  regressions against the Ada oracle across whole files.

## Decisions

(Under the maintainer's "use your discretion", 2026-12-13.)

- Private helpers get no doctests: rustdoc cannot run an example against a private item,
  and making items public for a test would change the API.
- The `extern "C"` functions get no Rust doctests (the C smoke test is their example).
- Methods that one example covers point at it: `Session`'s `language`, `is_finished`,
  `start` and `feed_line` say "example on `Session::new`"; `EnglishIndex::len` points at
  `from_records`.
- The workspace stays on edition 2021. Edition 2024 merges doctests into one binary,
  which would cut their compile time, but changing editions is a separate decision. The
  44 doctests run in about 8 s after compiling.

## Verification

- Each expected value in the new examples came from a run, not by hand. The first run
  failed 5 examples whose guesses were wrong (the weeded `young`, the index sizes, the
  `UNKNOWN` padding, `is_empty`), and those were corrected to the observed output.
- `make check` passed on the Fedora 45 image: fmt, clippy `-D warnings`, 3 unit tests,
  44 doctests, the integration tests.
- `make test` passed: the five Ada fixtures, then the Rust tests.
