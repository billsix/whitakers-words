# Port Whitaker's WORDS (Ada → Rust): a C-ABI core library + a text CLI driver

**Status:** in progress. 4 of the 5 `test/` fixtures are byte-identical to the Ada
`bin/words` (`05_multusque`, `20_ius`, `30_qualdupes`, `40_english`); `10_aeneid` is not
(3,194 differing lines on 2026-12-13, measured as below). Plan steps 1–7 and 9 are done;
step 8 (input normalization) is not.

**Priority:** 3

**Difficulty:** 8 (a ~28k-line Latin morphology engine; full parity is multi-session)

**Created:** 2026-10-27 (William Emerison Six <billsix@gmail.com>)

**Follows:**
`tasks/archive/2026/12/13/port-ada-to-rust-feasibility-and-reference-docs.md` (the study
that chose Rust); its findings are in
`tasks/reference/ada-architecture-and-port-rationale.md`.

## BLUF

Reimplement Whitaker's WORDS, an Ada Latin dictionary and inflectional-morphology
engine, in Rust as a reusable library with a C ABI plus a thin CLI, reading the shipped
text data directly. The bar is byte-identical output to the Ada `bin/words` on the five
`test/` fixtures, with the Ada build as the differential oracle. Done = all five
fixtures pass on the Rust CLI, and step 8 (plain-ASCII input normalization) is in.

## Context (read first)

- **Code map:** `rust/words-core/src/` — `types.rs` (the Ada enums), `records.rs`
  (entries, inflections, parses), `data/` (one parser per data file), `engine.rs` (`Db`:
  indexes, matching, enclitics, suffixes), `format.rs` (the Latin output,
  `dictionary_form`), `english.rs` (the `~E` index and search), `session.rs` (the
  interactive program), `cabi.rs` (the C ABI; header `include/words.h`). `rust/words/`
  is the CLI. Background on the Ada side:
  `tasks/reference/ada-architecture-and-port-rationale.md`.

- **Gates:** `make check` (fmt --check, clippy `-D warnings`, `cargo test`),
  `make c-smoke`, `make ada-build` + `make ada-test` (the oracle). CI runs all of them
  (`.github/workflows/checks.yml`); `make ci-local` runs the CI steps locally.

- **The oracle:** `make ada-build` builds `bin/words` and regenerates the gitignored
  `*.GEN`/`*.SEC` and `WORD.MDV`. The harness pipes `test/<name>/input.txt` through the
  program, deletes the banner and last line with `test/ignore-top-and-tail`, and diffs
  with `diff -Z -u --strip-trailing-cr` against `test/<name>/expected.txt`. The same
  pipeline on the Rust CLI:

  ```
  rust/target/release/words < test/<name>/input.txt | sed -f test/ignore-top-and-tail \
    | diff -Z -u --strip-trailing-cr - test/<name>/expected.txt
  ```

  Compare the untrimmed transcript too (`bin/words < input`) when changing the session
  layout: the trimmed comparison ignores trailing blank lines.

- **Progress metric:**
  `make shell-exec CMD="bash tasks/adhoc/port-ada-to-rust-core-library-and-cli/measure-10-aeneid.sh"`
  prints `10_aeneid`'s count of differing lines and PASS/FAIL for the other four
  fixtures. It leaves the diff in `rust/target/oracle/diff10.txt`. To see what a change
  did to single words, run `bin/words <word>` next to `rust/target/release/words <word>`
  in the container.

- **Running things in the container:** `make shell-exec CMD=...` cannot take single
  quotes or `$`. Put multi-step commands in a script under the gitignored
  `rust/target/oracle/` and run `make shell-exec SCRIPT=rust/target/oracle/<script>.sh`.
  That directory also holds the Ada transcripts of every fixture (`capture.sh`
  regenerates them).

- **Data facts the loaders are checked against:** 1,797 inflections; 39,335 dictionary
  entries; 79 uniques; addons 29 tackons (18 + 11 packons), 135 prefixes (6 tickons +
  129), 179 suffixes. `DICTLINE.GEN` is fixed-column (four 19-character stem fields,
  part of speech at column 77) and CRLF.

- **License:** Whitaker released program and data for any use; credit Whitaker and
  mk270.

## Decisions

Taken with the maintainer's go-ahead (William Emerison Six <billsix@gmail.com>,
2026-10-27) unless dated otherwise.

1. **Rust, library-first.** `words-core` is
   `crate-type = ["rlib", "cdylib", "staticlib"]` with an `extern "C"` surface, because
   the goal is one engine that C, C++ and (later) WASM consumers link. The CLI is a thin
   driver over it.
2. **Parse the shipped text data; ignore the Ada `Direct_IO` binary files.** They are a
   cache the `make*` tools regenerate, with no packed or representation-dependent layout
   worth reproducing. Where the Ada builds a derived file (the English index), the port
   derives it from the same text.
3. **Byte-identical output on the fixtures**, checked against the Ada binary, not
   "equivalent parses": the fixtures exist and the Ada builds, so parity is testable and
   leaves no judgment calls.
4. **Enums mirror the Ada `.ads` files**, `X`-first, with `Display` emitting the Ada
   token; output and matching both depend on the `X` = all/unknown convention.
5. **Fixed-width output lines are emitted untrimmed.** diffutils 3.12's `-Z` does not
   equate "trailing spaces" with "none" in this harness, so padding must match; meaning
   lines are trimmed as the Ada trims them.
6. **C-ABI results as a JSON string** (`words_analyze_json`, decided 2026-10-27): the
   simplest stable ABI. A flat-struct view can be added if a consumer needs zero-copy.
7. **Tests find the data at runtime** (walk up from the cwd for `INFLECTS.LAT`), not
   through `CARGO_MANIFEST_DIR`: `make rust-test` reuses a host-built `rust/target/`,
   whose baked absolute path does not exist in the container.
8. **English mode is a literal port** (2026-12-13). `makeewds`' `Extract_Words` decides
   which words are indexed through its index arithmetic, including out-of-range reads
   whose `Constraint_Error` handler keeps the words found so far. A cleaned-up rewrite
   would index different words. The Rust indexes with 1-based checked helpers that
   return `Err(ConstraintError)` where the Ada raises.
9. **The CLI reproduces the interactive Ada program** (2026-12-13) rather than a
   word-at-a-time loop, so the fixture harness and full-transcript diffs apply to it
   unchanged.

## Work log

### 2026-10-27 — steps 1–7, suffixes, C ABI, container build

- **Steps 1–5.** Built the `rust/` workspace (`words-core` + `words`); the data model in
  `types.rs` (every enum from a `latin_enum!` macro giving `Display`/`FromStr`) and
  `records.rs`; and parsers for `INFLECTS.LAT` (1,797 records), `DICTLINE.GEN` (all
  39,335 entries, zero errors; the MNPC is the 1-based index in file order),
  `ADDONS.LAT` and `UNIQUES.LAT` (structural only: addon entry lines and unique
  inflection lines kept verbatim).
- **Step 6, the engine** (`engine.rs`): folded ending and stem indexes;
  `run_inflections`; `reduce` (the Ada `Reduce_Stem_List` agreement rules with its `<=`
  containment operators); `order_stems` and `dedup_stems`; enclitic
  `-que`/`-ne`/`-ve`/`-est` stripping.
- **Step 7, the formatter** (`format.rs`): inflection lines, `dictionary_form`, the
  flags and meaning lines, and the `Cycle_Over_Pa`/`Put_Parse_Details` grouping
  (repeated inflection blocks and dictionary forms print once). `05_multusque` became
  byte-identical, then `20_ius`.
- **Suffix application** (`Apply_Suffix`: `subtract_suffix`, the Root→Target transform
  from the parsed suffix entry line) made `30_qualdupes` pass. Prefix application was
  left for later.
- **Step 9, the C ABI** (`cabi.rs`): an opaque `Db` handle,
  `words_db_open`/`words_db_close`, `words_analyze_json`, `words_render`,
  `words_string_free`; panic-caught and null-tolerant; JSON hand-written to avoid a
  serde dependency. Header `include/words.h` is hand-maintained (`cbindgen.toml` can
  regenerate it); `examples/c_smoke/` links `libwords_core.a` from C.
- **Container build system**, following the maintainer's per-project template: a Fedora
  44 `Dockerfile` carrying both toolchains, installed by the host-runnable
  `entrypoint/01-install-base.sh`; a root `Makefile` orchestrator (`image`, `shell`,
  `shell-exec`, `ada-build`, `ada-test`, `rust-build`, `rust-test`, `check`, `format`,
  `c-smoke`, ...). The original Ada Makefile became `ada.mk`, and CI now calls
  `make -f ada.mk`. Added `CLAUDE.md` and rewrote `README.md`. The Rust tree was made
  rustfmt- and clippy-clean so `make check` could gate it, and the tests switched to
  runtime data lookup (decision 7). `make image`, `make check`, `make ada-test` (5/5)
  and `make c-smoke` all passed.

### 2026-11-12 — side task

The maintainer added a task to drop `-it` from `make format`, independent of the port;
it was done and archived on 2026-12-13
(`tasks/archive/2026/12/13/remove-tty-flag-from-batch-make-targets.md`).

### 2026-12-13 — English mode and the session layer (agent commits authorized for the session)

- **English mode** (`english.rs`) ported the three Ada steps that build `EWDSFILE.GEN` —
  `makeewds` (word extraction with the `Weed`/`Weed_All` stop-word lists), the
  `LC_COLLATE=C sort`, `makeefil` (dedup) — and `Search_English` (binary search,
  part-of-speech filter, stable rank sort, six-hit trim with `*`). The index is built
  from `DICTLINE.GEN` on the first lookup (`Db::english`). Findings that shaped it:
  - `Add_Hyphenated`, applied first, is the identity: its `Hyphenated` flag is never
    set.
  - The Ada's meaning keeps the CR from the CRLF file (`Head (S (L + 2 .. Last), 80)`),
    which decides whether a meaning's last letter is indexed.
    `dict::parse_with_ada_meanings` keeps that view (`Db::ada_means`) beside the cleaned
    `DictionaryEntry::mean`.
  - `makeefil` writes a null first record and never writes the last run; the binary
    search sees both, so the port keeps both.
  - `tests/english.rs` checks the generated, sorted lines against the Ada-built
    `EWDSLIST.GEN`: all 149,326 identical. It skips with a message where the Ada data is
    not built.
- **Session layer** (`session.rs`) reproduced the interactive program: banner, `\n=>`
  prompts, `Blank exits =>` and the two-blank-line exit, `~E`/`~L`, the END_ERROR
  message at end of input, and the Ada line splitting (`String_Before_Dash`,
  `Strip_Non_Alpha_Etc`, `Make_Words`, the trailing-period drop, `Do_Qvae_Kludge`). The
  CLI became a loop over it and, given arguments, prints only the analyses as the Ada
  command-line mode does. `tests/fixtures.rs` now runs `session::run` and trims as the
  harness does. The first version added one blank line too many after a Latin line; only
  the untrimmed comparison showed it.
- **Verb dictionary forms** were completed against the Ada `Dictionary_Form` (impersonal
  verbs, `sum` compounds, conjugations 5–9, semideponents, 6 1): English output reaches
  many more entries than the Latin fixtures did, and the earlier port had defaulted
  those cases.
- **C ABI:** added `words_search_english(db, "word [POS]")`, declared in `words.h` and
  called from the C smoke test.
- `40_english` became byte-identical. `make check`, `make c-smoke`, `make ada-build` and
  `make ada-test` (5/5) passed.
- Archived the feasibility study, moving its findings to
  `tasks/reference/ada-architecture-and-port-rationale.md`.

### 2026-12-13 — the Latin output sweep

Ported `List_Sweep` as `sweep.rs`; detail in
`tasks/archive/2026/12/13/port-latin-output-trimming.md`. `10_aeneid` went from 5,436 to
3,194 differing lines (the measurement script's count; the earlier 5,481 counted
differently), and the lines only the Rust prints from 2,055 to 603. On the way it found
that the Ada tries one ending's inflections in reverse file order, and that
`Cycle_Over_Pa` starts a block at every change of part of speech. `words_analyze_json`
now returns the swept analyses, the ones the CLI prints.

## Known differences from the Ada (outside the harness's view)

- Meaning lines carry no trailing CR.
- The banner's stem count is the Rust stem-index size (93,826). The Ada prints 62,084,
  the line count of `STEMLIST.GEN` from its `makestem` tool, which the text alone does
  not give without porting that tool. The harness deletes the banner.
- `#` (parameters), `!` (developer modes) and `@file` input are not ported; such lines
  are parsed as Latin.

## Next action: `10_aeneid`

Measured on 2026-12-13 (3,194 differing lines: 2,638 only the Ada prints, 603 only the
Rust), largest first:

1. **Pronoun dictionary forms**: 212 Rust lines such as `i  PRON` where the Ada prints
   `is, ea, id  PRON` (`dictionary_form` for pronouns in `format.rs`; the Ada is
   `Dictionary_Form` in `src/latin_utils/latin_utils-dictionary_package.adb`). Probably
   the cheapest large win.
2. **First-declension pronouns** (`qui`, `quae`, `quod`, `quis`): 289 missing `PRON 1 0`
   lines plus their meanings. `reduce` skips entries of declension 1 (the Ada's Regular
   restriction); the Ada reaches them on a separate pronoun/packon pass in `Word`
   (`src/words_engine/words_engine-word_package.adb`). `sweep.rs` already orders them by
   pronoun kind and relabels them `1 0`.
3. **`sum`/`esse`** (39 missing lines, `s.um V 5 1`): the verb `esse` is not found.
4. **Tricks and syncope** (`tricks.adb`, ~1,077 lines): 96 trick notes (`Syncope`,
   `Two words`, `Slur`, ...) and most of the 166 words the Rust calls UNKNOWN that the
   Ada resolves. The riskiest part for parity.
5. **ADJ→ADV** (`Fix_Adverb`, called by `Handle_Adverb` before the sweep): 12
   "Converting ADJ to ADV" analyses; needs the PPP explanation output.
6. **Prefixes** (`Apply_Prefix`), and the suffix blocks the Rust prints that the Ada
   does not (`noris`: the Ada finds a syncope first).
7. **Compounds with `sum`** (`Compounds_With_Sum`, the `Used_Next_Word` path of
   `Analyse_Line`).

Then step 8, input normalization.

## Open questions (use discretion; decide at the step)

1. **Typed macrons in step 8.** Options: none (fold and strip only), a trailing mark
   (`a=` → ā), or doubling (`aa` → ā). Leaning: none for v1, which is lowercase, strip
   diacritics, `v→u`, `j→i`, `æ→ae`, `œ→oe`.
2. **Data location.** The port reads a data directory (`WHITAKERS_WORDS_DATADIR`, else a
   search upward for `INFLECTS.LAT`). Still open: whether to also embed the data with
   `include_bytes!` for a self-contained library. Leaning: keep the directory, add a
   build-time default.
