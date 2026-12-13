# The Ada WORDS: architecture, and why the port is Rust parsing the text data

What the Ada program is made of, which parts the Rust port has to reproduce, and why the
port took the shape it has. The port's current state and plan are in
`tasks/port-ada-to-rust-core-library-and-cli.md`. Studied 2026-10-24; Rust chosen by the
maintainer (William Emerison Six <billsix@gmail.com>, 2026-10-27).

## The Ada program

About 28k lines in a layered stack whose bottom three layers are GNAT library projects:

- `src/latin_utils/` — the data model: `latin_utils-inflections_package.ads` (parts of
  speech, cases, tenses, `Stem_Type`, `Meaning_Type`),
  `latin_utils-dictionary_package.ads` (the `Dictionary_Entry` variant record),
  `strings_package`, `config`.
- `src/support_utils/` — data-file access: `word_support_package` (stem/index files),
  `addons_package` (`ADDONS.LAT`), `uniques_package` (`UNIQUES.LAT`), `dictionary_form`.
- `src/words_engine/` — the engine: `parse.adb` (line splitting, the Latin/English
  dispatch), `word_package.adb` (dictionary and stem search), `list_package.adb` (output
  formatting), `tricks.adb` (orthographic heuristics, about 1,077 lines and the part
  most likely to break output parity), `search_english` + `english_support_package`,
  Roman numerals.
- `src/commands/` + `src/tools/` — the executables: `words` (the user program) and the
  `make*` data compilers.

## The data: text is the source, the binary files are a cache

The shipped data is ASCII text: `DICTLINE.GEN` (fixed columns, CRLF, 39,335 entries),
`INFLECTS.LAT`, `ADDONS.LAT`, `UNIQUES.LAT`. The `*.GEN`/`*.SEC` runtime files
(`DICTFILE`, `STEMFILE`, `INDXFILE`, `EWDSFILE`, `INFLECTS.SEC`) are `Ada.Direct_IO`
record images that the `make*` tools regenerate from that text. `src/` has no
`pragma Pack`, representation clauses or `Unchecked_Conversion`, so nothing about the
binary layout is worth reverse-engineering: the port parses the text and builds its own
indexes. Two generated *text* files are useful as oracles for the port's own builds:
`EWDSLIST.GEN` (the English word list; `rust/words-core/tests/english.rs` checks it) and
`STEMLIST.GEN`.

## Why Rust

The goal was to remove the Ada while keeping one engine that C, C++, native and web
programs can call.

- **Rust:** `crate-type = ["rlib", "cdylib", "staticlib"]` with `extern "C"` gives
  `.so`/`.a` and a C header directly; WASM is a further target. Ada variant records map
  to Rust enums with data, padded fixed strings to trimmed `String`s, Ada enums to
  `FromStr`/`Display`. Largest porting effort of the three.
- **Python:** quickest to write, and reimplementations exist, but a library that C++
  links is not natural (embedding CPython, Cython, Nuitka). Fits a CLI or web service
  only.
- **Go:** `-buildmode=c-shared` works, but every call crosses cgo with the Go runtime
  and GC, and there is no comparable browser-WASM path.

Decisions that followed, recorded in the port task: library-first with a thin CLI;
byte-identical output to the Ada `bin/words` on the `test/` fixtures as the acceptance
bar, with the Ada build as the differential oracle; parse the text data, never the
binary files.

## Prior art (listed 2026-10-24, not assessed in depth)

- Rust: `github.com/cqb13/vocab-vault` (Latin dictionary with two-way translation); the
  `ldict` crate (a data consumer, not an engine).
- Python: `github.com/blagae/whitakers_words` (drops English-to-Latin and multi-word
  input), `github.com/segetes/open_words` (from `ArchimedesDigital/open_words`).
- TypeScript: `github.com/Templar-Development/Open-Words-TS` (unmaintained).
- mk270's `prepare-for-api`, `pure-split-lib` and `3-split-out-library` branches of
  `github.com/mk270/whitakers-words` attempt library extraction in Ada.
- `whitaker-words-jsonisator`: the data as JSON, a reference for the parsed model.

## License

`LICENCE.txt` releases program and data for any use ("you can sell it as your own"), so
a Rust derivative, including a commercial C-ABI library, is permitted. Credit Whitaker
and mk270.
