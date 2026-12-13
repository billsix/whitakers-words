# Port Whitaker's WORDS (Ada → Rust): a C-ABI core library + a text CLI driver

**Status:** in progress — go-ahead given (maintainer, 2026-10-27). **Steps 1–7 done and verified: the
first milestone is MET** — fixture `05_multusque` is byte-identical to the Ada `bin/words` under the
exact harness (`diff -Z --strip-trailing-cr`); `20_ius` and `30_qualdupes` pass too (3 of 5). Remaining:
step 8 (input-normalization polish) and the last two fixtures (`10_aeneid` needs tricks/syncope +
fuller coverage; `40_english` needs English mode). **Step 9 (C ABI) is done** — see Progress.
**Priority:** 3 **Difficulty:** 8 (a ~28k-line Latin morphology engine; full byte-parity is multi-session)
**Created:** 2026-10-27 (William Emerison Six <billsix@gmail.com>)
**Supersedes the study half of:** `tasks/archive/2026/12/13/port-ada-to-rust-feasibility-and-reference-docs.md` (that task's
language/scope recommendation is now decided — see Decisions).

## BLUF

Reimplement Whitaker's WORDS — an Ada Latin dictionary + inflectional-morphology engine — in **Rust**,
as a **reusable core library with a C ABI** (so C/C++/other langs and WASM can embed it) plus a **thin
text CLI driver**, adding an **input-normalization feature** (an English speaker types plain ASCII and
the program maps it to the letters/accents the engine expects). The port **parses the shipped plain-text
data directly** (`DICTLINE.GEN`, `INFLECTS.LAT`, `UNIQUES.LAT`, `ADDONS.LAT`) and ignores the Ada
`Direct_IO` binary pipeline. **Parity bar = byte-identical output to the Ada `bin/words` on the 5
`test/` fixtures**, checked with the Ada binary as a differential oracle. "Done" for the first milestone
= the common POS (noun/verb/adjective/adverb) analyze+format path reproduces fixture `05_multusque`
byte-for-byte; full parity (tricks/syncope/all POS/English mode) is the stretch.

## The Ada oracle — build + run + test (the most important resumption asset)

GNAT 16.2.1 + gprbuild **are installed** (added to both sandboxes' `01-install-base.sh`, staged). The
reference binary builds and **all 5 fixtures PASS**:

```
cd /foo/opt/whitakers-words
make all                      # builds bin/words + the make* tools + regenerates *.GEN/*.SEC (exit 0; ~minutes)
(cd test && ./run-tests.sh)   # -> 05_multusque/10_aeneid/20_ius/30_qualdupes/40_english all PASS
echo 'rem acu tetigisti' | bin/words     # scripted use: pipe stdin
```

- `bin/words` prints a banner + a `=>` prompt (to stdout) then the parse; the test harness pipes
  `test/<name>/input.txt` through `bin/words` and filters with **`test/ignore-top-and-tail`** (strips
  banner + trailing prompt), then `diff -Z -u --strip-trailing-cr` against `test/<name>/expected.txt`.
  Reuse that exact trim+diff for the Rust differential oracle.
- Needs `WORD.MDV` (copy `test/WORD.MDV_template` → `WORD.MDV`; gitignored) and the generated data
  files (gitignored). Build artifacts (`bin/ obj/ lib/ *.GEN *.SEC WORD.MDV` + the generated
  `src/latin_utils/latin_utils-config.adb`) are **all in `.gitignore`** — the working tree stays clean
  after `make all`, so don't commit them.
- Loaded data sizes (from the banner, a sanity check for the Rust loaders): **1797** inflection
  entries, **62084** general dictionary stems, **79** uniques, ADDONS = 18+11 tackons / 6+129 prefixes
  / 179 suffixes. (The dictionary has ~39k *entries*; 62084 is the *stem* count.)

## Data model (the Ada type system — authoritative in the two `.ads` files)

Read `src/latin_utils/latin_utils-inflections_package.ads` (the morphology model) and
`…-dictionary_package.ads` (the dictionary-entry model) before writing the Rust types; map Ada variant
records → Rust enums-with-data. Every enum's **first variant is `X` = all/none/unknown** (keep it;
output and matching rely on it). Key enums (Rust: derive `PartialEq,Eq,Clone,Copy`, a `FromStr`, and a
`Display` that emits the Ada token):

- `PartOfSpeech`: X N Pron Pack Adj Num Adv V Vpar Supine Prep Conj Interj Tackon Prefix Suffix
- `Gender`: X M F N C | `Case`: X Nom Voc Gen Loc Dat Abl Acc | `Number`: X S P | `Person`: 0..3
- `Comparison` (degree): X Pos Comp Super | `Tense`: X Pres Impf Fut Perf Plup Futp
- `Voice`: X Active Passive | `Mood`: X Ind Sub Imp Inf Ppl
- `NounKind`: X S M A G N P T L W | `PronounKind`: X Pers Rel Reflex Demons Interr Indef Adject
- `VerbKind`: X To_Be To_Being Gen Dat Abl Trans Intrans Impers Dep Semidep Perfdef
- `NumeralSort`: X Card Ord Dist Adverb | `Age`: X A B C D E F G H | `Frequency`: X A B C D E F I M N
- dictionary-only: `DictionaryKind` (X Addons Xxx Yyy Nnn Rrr Ppp General Special Local Unique),
  `Area` (X A B D E G L P S T W Y), `Geo` (X A B C D E F G H I J K N P Q R S U), `Source` (X A..Z).
- `Decn` = {which: 0..9, var: 0..9} (declension/conjugation). `StemKey` 0..9. `MaxStemSize`=18,
  `MaxMeaningSize`=80, `MaxEndingSize`=7.

Records: the morphology side is `Quality` = per-POS record (Noun/Pron/Pack/Adj/Num = Decn+Case+Number
+Gender(+Comparison for Adj / +Sort for Num); Adv = Comparison; Verb = Decn+TVM+Person+Number; Vpar =
Decn+Case+Number+Gender+TVM; Supine = Decn+Case+Number+Gender; Prep = Case; Conj/Interj/Tackon/Prefix/
Suffix = empty). An **`InflectionRecord`** = {Quality, StemKey, Ending{size,chars}, Age, Freq}. The
dictionary side is `DictionaryEntry` = {Stems:[4], Part (per-POS entry: Noun=Decn+Gender+Kind, Verb=
Decn+Kind, Adj=Decn+Comparison, Num=Decn+Sort+Value, Prep=Case, …), Translation{Age,Area,Geo,Freq,
Source}, Meaning:String}. A result parse is `ParseRecord` = {Stem, InflectionRecord, DictionaryKind, MNPC}.

## Data file formats (parse the text directly)

- **INFLECTS.LAT** (1797 entries): **whitespace-delimited tokens**, human-readable; `--` starts a
  comment to EOL; blank lines group. Shape: `POS <morph tokens…> <stem_key> <ending_size> [<ending>]
  <age> <freq>`. Examples: `ADV    POS 1 0       X A` (POS=Adv, degree Pos, key 1, ending_size 0 so no
  ending, Age X, Freq A); `PREP   GEN 1 0       X A`; `CONJ   1 0           X A`; first-decl noun rows
  carry a real ending (`N  1 1 NOM S F  1 1 a  X A`-ish — confirm against the FIRST DECLENSION block).
  The morph tokens between POS and stem_key vary per POS (same field order as the `Quality` record).
- **DICTLINE.GEN** (~39k entries, ~6.1 MB): **fixed-column**. **4 stems, each a 19-char left-justified
  field** → cols 1–19, 20–38, 39–57, 58–76; **POS code begins at col 77**. After POS come the per-POS
  Part fields, then the 5-letter translation flags (Age Area Geo Freq Source, e.g. `X X X C G`), then
  the **meaning** text to end of line. (Measured: `re`+`re` → stem2 at col 20; `res` (1 stem) → POS `N`
  at col 77.) Confirm the exact post-POS field offsets against the Ada `dictionary_package` /
  `word_support_package` `Get(Source,…)` parser when precision matters.
- **UNIQUES.LAT** (79): 3-line records — headword / an inflection+flags line / meaning.
- **ADDONS.LAT**: prefixes/suffixes/tackons/enclitics (`-que`, `-ne`, `-ve` stripping lives here).

## Output format (the byte-parity target — see `test/*/expected.txt`)

Per analysis group, `words` emits, in order:
1. one line **per inflected form**: `<stem>.<ending>` left-justified in a ~21-char field, then the POS
   code, then the morphology codes in fixed columns — e.g. `mult.a               N      1 1 NOM S F` ,
   `mult.a               V      1 1 PRES ACTIVE  IMP 2 S` . (Trailing spaces are significant; the diff
   uses `-Z` = ignore-trailing-whitespace, so trailing padding is forgiven but internal columns are not.)
2. the **dictionary line**: lemma forms, POS, `(1st/2nd/3rd/…)` declension name, gender/kind, `[flags]`
   — e.g. `multa, multae  N (1st) F   [XLXCO]  ` . (This is `list_package.adb`, ~1,120 LOC — the fiddly
   part.)
3. the **meaning** line(s). A `*` line marks an unresolved/tricks path.

## Decisions (settled by the maintainer's go-ahead, 2026-10-27)

1. **Language = Rust.** 2. **Library-first:** a `words-core` crate, `crate-type =
   ["rlib","cdylib","staticlib"]`, with an `extern "C"` surface + a cbindgen-generated C header (the
   stated goal: embeddable from C/C++/other C-ABI langs; WASM is a bonus via `wasm-bindgen` later).
3. **Thin text CLI driver** (`words` bin crate) over the library — mirror the Ada I/O loop enough to
   reuse the fixtures. 4. **Input normalization feature:** accept plain ASCII and map to engine input —
   lowercase, Unicode-NFD strip of macrons/diacritics (ā→a …), `æ→ae`/`œ→oe`, and the classical `v→u` /
   `j→i` folding the dictionary uses. (Reverse macronized *output* is out — the data "does not support
   vowel length".) 5. **Parse the text data directly**; drop the Ada binary `make*` pipeline; build the
   port's own in-memory indexes at startup. 6. **Parity bar = byte-identical on the 5 `test/` fixtures**
   via the Ada differential oracle (per `~/.claude/reference/porting-with-an-output-oracle.md`).

## Plan (build order; small checkpoint commit per step; tests each step)

Workspace at **`rust/`** (sibling of `src/`): `rust/words-core/` (lib) + `rust/words/` (CLI) +
`rust/words-core/cbindgen.toml`. House style: **annotate every binding**; **doctests by default**
(`~/.claude/reference/doctests-by-default.md`) for Rust unit tests, plain `#[test]` for table/integration.

1. Scaffold the workspace + `words-core` skeleton + CI-ish `cargo test`; commit.
2. Data-model enums + `FromStr`/`Display` (emit Ada tokens) + records; doctests; commit.
3. `INFLECTS.LAT` parser → `Vec<InflectionRecord>` + an ending index; tests vs known rows; commit.
4. `DICTLINE.GEN` parser → dictionary + stems index (fixed-column); tests vs known entries (res/mult/
   acus/tango); commit.
5. `UNIQUES.LAT` + `ADDONS.LAT` (enclitic/prefix/suffix) parsers; commit.
6. Engine: for an input word, try every stem/ending split, match endings against inflections per POS,
   look up stems, assemble `ParseRecord`s; enclitic stripping; commit.
7. Output formatter (`list_package` analogue) to the fixture format; wire the differential oracle
   (reuse `test/ignore-top-and-tail` + `diff -Z`); iterate until `05_multusque` is byte-identical; commit.
8. Input-normalization module + tests; CLI driver loop; commit.
9. C-ABI surface (`extern "C"` analyze(input)->serialized parses; free fn) + cbindgen header; a tiny C
   smoke `main` that links it; commit. Then broaden POS/tricks/syncope toward the other 4 fixtures.

## Parity / verification strategy

Keep a Rust integration test that runs `bin/words` (the oracle) and the Rust CLI on the same inputs and
diffs them with the fixture harness's trim+flags. Build the oracle once (`make all`); regenerate only if
the data changes. Start from the `test/` fixtures, then feed arbitrary Latin to catch divergences the
fixtures miss. `tricks.adb` (~1,077 LOC orthographic heuristics) is the known fidelity hotspot — leave
it last and gate it behind the differential oracle.

## Prior art to diff before reinventing (network is available in-sandbox)

Rust **`github.com/cqb13/vocab-vault`** (active Rust Latin dict — study its data parsing first), the
`ldict` crate; Python `github.com/blagae/whitakers_words`, `github.com/segetes/open_words`; mk270's own
`prepare-for-api` / `pure-split-lib` branches (library extraction attempts). Reuse approach, not code,
unless license + fit are clean; the port's architecture (library-first + C ABI + input-norm) is ours.

## Progress (William Emerison Six <billsix@gmail.com>, 2026-10-28)

Workspace lives at `rust/` (gitignored `rust/target/`, `rust/Cargo.lock` committed). Build/test on the
host: `cd rust && cargo test`. **Or via the container build system (2026-10-28):** `make check`
(fmt --check + clippy -D warnings + cargo test), `make rust-test`, `make ada-build`/`make ada-test`,
`make c-smoke`; `make help` lists all. The container carries both toolchains; see `CLAUDE.md` and the
root `Makefile`/`Dockerfile`/`entrypoint/` (Ada native build is `ada.mk`, which CI invokes directly).

The whole containerized gate was run green 2026-10-28: `make image`, `make check`, `make ada-test`
(5/5), `make c-smoke`. Tests locate the data at runtime (walk up from the cwd for `INFLECTS.LAT`) so
they pass whether built on the host or in the container (where the mount path differs from the baked
`CARGO_MANIFEST_DIR`). The Rust tree is rustfmt- and clippy-clean (`-D warnings`).

- **Step 1 — scaffold.** `rust/Cargo.toml` workspace; `words-core` lib crate (`crate-type =
  ["rlib","cdylib","staticlib"]`); `words` bin crate (placeholder `main`). Builds clean.
- **Step 2 — data model.** `words-core/src/types.rs` (every enum via a `latin_enum!` macro giving a
  correct-by-construction `Display` = Ada token and `FromStr`; `X`-first + `Default`) and
  `records.rs` (`Quality`, `InflectionRecord`, dictionary `PartEntry`/`DictionaryEntry`,
  `ParseRecord`, all the morphology/entry structs). Mirrors the two `.ads` files.
- **Step 3 — `INFLECTS.LAT` parser** (`data/inflects.rs`): cursor-based, per-POS morph token counts.
  Parses the real file to **exactly 1797** records (= Ada banner).
- **Step 4 — `DICTLINE.GEN` parser** (`data/dict.rs`): fixed columns (stems `[0..19]`,`[19..38]`,
  `[38..57]`,`[57..76]`; POS at byte index 76), per-POS part fields, 5 flag tokens, meaning =
  remainder (keeps a leading `|`). Parses all **39335** entries with zero errors. MNPC = 1-based index
  into this `Vec` (file order preserved).
- **Step 5 — `ADDONS.LAT` + `UNIQUES.LAT` parsers** (`data/addons.rs`, `data/uniques.rs`): structural
  (kind/text/meaning for addons; headword/meaning for uniques). Counts match the banner (prefix/suffix/
  tackon = 135/179/29; uniques = 79). **Deferred:** typed parsing of the addon entry-fields line and
  the unique inflection line (`entry_line` kept verbatim), plus the morphological *application* of
  prefixes/suffixes — none of that is on the milestone-1 (`05_multusque`) path.

- **Step 6 — engine** (`engine.rs`): `Db` loads the four files and builds a folded-ending index, a
  folded-stem index (`stem → (entry_idx, key)`), and the enclitic tackon list. `run_inflections`
  (blank endings + every 1..=7 suffix), `reduce` (the Ada `Reduce_Stem_List` matching: key/POS/decl
  agreement with the `<=` containment ops and `Eff_Part`/`*_From_Key` helpers, Regular restriction),
  `order_stems` (MNPC → ending size → `Quality "<"` → dict kind) and `dedup_stems`, plus `analyze`
  (enclitic `-que`/`-ne`/`-ve`/`-est` via `subtract_tackon`, prepending the tackon). Prefix/suffix
  application, syncope and `tricks` are NOT ported.
- **Step 7 — formatter** (`format.rs`): the quality field (fixed 35-col, `Quality_Record_IO.Put`
  widths), the inflection line (Pearse off, Age/Freq words), `dictionary_form` (the 711-line lemma
  reconstruction for N/Pron/Adj/Adv/V/Num), the dictionary-form line + `[flags]` + age/freq words, the
  meaning line (`Trim(Head(Trim_Bar(·),79))`), and the `Cycle_Over_Pa` + `Put_Parse_Details` grouping/
  merge (identical-inflection blocks print once; same dictionary-form prints once; meanings print on
  change — reproduces the two-entry `virtus` merge). **Trailing spaces are significant** — diffutils
  3.12 `-Z` does NOT collapse "trailing spaces" vs none, so the fixed-width lines are emitted un-trimmed
  (only meaning lines are trimmed, matching the Ada `Trim`). Regression tests:
  `words-core/tests/fixtures.rs` asserts 05 + 20 byte-parity; the CLI (`words`) reads the datadir from
  `WHITAKERS_WORDS_DATADIR` (else searches upward for `INFLECTS.LAT`).

- **Step 9 — C ABI** (`cabi.rs`, 2026-10-28): an opaque `Db` handle with
  `words_db_open`/`words_db_close`, `words_analyze_json` (a stable JSON string — one object per raw
  `ParseRecord`: stem/ending/pos/features/age/freq/dict_kind/mnpc/dictionary_form/meaning),
  `words_render` (the CLI text), and `words_string_free`. Panic-caught + null-tolerant at the boundary;
  hand-written JSON (no serde dep). Header: `rust/words-core/include/words.h` (hand-maintained;
  `cbindgen.toml` provided to regenerate). C smoke test: `rust/words-core/examples/c_smoke/` (`smoke.c`
  + `build.sh` links `libwords_core.a` and runs — verified). Rust-level ABI tests are in `cabi.rs`.
- **Container build system** (2026-10-28, conforms to the maintainer's per-project template): root
  `Dockerfile` (Fedora 44 + both toolchains, install via host-runnable `entrypoint/01-install-base.sh`)
  + root `Makefile` (orchestrator: `image`/`shell`/`shell-exec`/`ada-build`/`ada-test`/`rust-build`/
  `rust-test`/`check`/`format`/`c-smoke`/`test`/`clean`/`image-export`/`import`, `PODMAN_RUN_FLAGS`
  off `NESTED_PODMAN`) + `entrypoint/{shell.sh,format.sh,dotfiles/.extrabashrc}`. The original Ada
  Makefile moved to `ada.mk` (CI updated to `make -f ada.mk`). Root `CLAUDE.md` + rewritten `README.md`.

### Fixture status (run `cd rust && cargo test` or `make check`; or diff the CLI against `test/*/expected.txt`)

- `05_multusque` ✅ · `20_ius` ✅ · `30_qualdupes` ✅ (**suffix application** done, 2026-10-28:
  `Apply_Suffix` in `engine.rs` — `subtract_suffix` with connect char, the Root→Target transform via
  the parsed suffix entry-fields line, SUFFIX line + ordered results per suffix, no global reorder).
- `40_english` ❌ needs **English mode** (`~E` toggles the English→Latin `search_english` subsystem).
- `10_aeneid` ❌ real Aeneid text — needs **tricks/syncope**, more POS coverage, and prefixes.

**Prefix application is still deferred** (`Apply_Prefix`); only suffixes are ported. The suffix
entry-fields line is now parsed (`parse_suffix`/`part_from_tokens`); the unique inflection line and the
prefix/tackon entry lines remain verbatim.

### Open-question leanings taken (per "use discretion; decide at the step")

Not yet reached, so not yet committed in code, but recording the intended calls: Q1 input norm v1 =
lowercase + strip-diacritics + `v→u`/`j→i` + `æ/œ` (no typed macrons); Q2 C-ABI = stable JSON string
first; Q3 data = read from a datadir (not `include_bytes!`). Revisit each at its step.

### Next action: English mode (unblocks `40_english`) — agreed next, 2026-10-28

The Ada oracle is built (`make -f ada.mk all`; `bin/words` + gitignored `bin/ obj/ *.GEN *.SEC
WORD.MDV`). Iterate any new feature against it with `test/ignore-top-and-tail` + `diff -Z
--strip-trailing-cr` (or just `make ada-test` to re-confirm the oracle, `make check` for the port).

**Next (the maintainer said to do this next): English mode**, to pass `40_english`. Port
`src/words_engine/words_engine-search_english.adb` + the English-support package + the `~E` toggle
(the `40_english` input starts with `~E`), and load the `EWDS` English-word data. Note: WORDS builds
`EWDSFILE.GEN` with the `make*` tools; the port should parse the English word list directly (same
"parse text, not the binary" rule). Fairly independent of the Latin engine.

Then, in rough priority order:
- **Prefix application** (`Apply_Prefix`: `Subtract_Prefix`, prefix Root/Target) — the remaining affix
  half (suffixes are done). Helps some of `10_aeneid`.
- **tricks/syncope + fuller POS** (unblocks the rest of `10_aeneid`): `tricks.adb` (~1,077 LOC) is the
  fidelity hotspot; gate strictly behind the oracle. Large.
- **Step 8 polish:** input-normalization module (macron/æ/œ + `v→u`/`j→i` beyond the current
  lowercasing). (Steps 1–7, suffixes, and step 9 C ABI are done.)

## Session handoff (state at 2026-10-28)

- Steps 1–7 + suffix application + step 9 (C ABI) + the container build system done; `05_multusque` +
  `20_ius` + `30_qualdupes` byte-identical (regression-guarded in `rust/words-core/tests/fixtures.rs`);
  C ABI guarded in `cabi.rs` + the `c_smoke` example. Full containerized gate green (`make image`,
  `make check`, `make ada-test` 5/5, `make c-smoke`).
- **Git:** the maintainer commits outside the container on their own schedule (they committed this
  session's work as the "mid work" / "updated for dockerfile" commits); the port + build system are in
  history. The agent's job is to **stage** finished units (`git add` by path) and stop. Don't read an
  absence of agent commits as work lost. (A prior-session, 2026-10-27, commit go-ahead does NOT carry.)
- **Next session:** confirm the personal overlay is mounted (it was empty in-sandbox 2026-10-28; the
  real one lives at `/foo/opt/dotfiles/.ai-coding-conventions.personal.md` and the maintainer was fixing
  the mount), then start English mode (above).
- **Repo identity:** work on the fork `github.com/billsix/whitakers-words` (remotes: `github`/`origin`
  = billsix + the Pi box; `upstream` = mk270 — read-only). Cite the GitHub URL in committed docs.
- **License:** effectively public domain (Whitaker released program + data for any use); a Rust
  derivative, incl. a commercial C-ABI library, is fine — credit Whitaker/mk270.
- **Toolchain present:** rustc/cargo 1.99, gnat 16.2.1, gprbuild 26.0.0.

## Open questions (use discretion; decide when you reach the step)

1. The exact **typed-macron input scheme** for the normalization feature — options: none (just
   fold/strip, recommended for v1), a trailing mark (`a=`→ā), or doubling (`aa`→ā). v1: lowercase +
   strip-diacritics + `v→u`/`j→i` + `æ/œ`; revisit if the maintainer wants typed macrons.
2. **C-ABI serialization** of parse results — **DECIDED 2026-10-28: a stable JSON string**
   (`words_analyze_json`), one object per `ParseRecord`. A flat-struct view can be added later if a
   consumer needs zero-copy.
3. Whether to **vendor the data files into the crate** (`include_bytes!`) or read them from a datadir
   (like Ada's `WHITAKERS_WORDS_DATADIR`). Lean: datadir with a build-time default, for the offline/
   self-contained-image rule.
