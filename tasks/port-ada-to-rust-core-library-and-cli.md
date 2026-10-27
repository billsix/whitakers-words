# Port Whitaker's WORDS (Ada → Rust): a C-ABI core library + a text CLI driver

**Status:** in progress — go-ahead given (maintainer, 2026-10-27); **no Rust written yet**, this doc is
the cold-start plan + everything learned in the study pass.
**Priority:** 3 **Difficulty:** 8 (a ~28k-line Latin morphology engine; full byte-parity is multi-session)
**Created:** 2026-10-27 (William Emerison Six <billsix@gmail.com>)
**Supersedes the study half of:** `tasks/port-ada-to-rust-feasibility-and-reference-docs.md` (that task's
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

## Session handoff (state at 2026-10-27 pause)

- **No Rust code exists yet** — this is the plan only. Next action: step 1 (scaffold `rust/`).
- **Standing authorizations in effect for THIS repo** (maintainer, 2026-10-27): read/write confirmed
  (no prompts); **commit authorized** — make small checkpoint commits as you go; **gpg signing off is
  authorized temporarily** (toggle `git config commit.gpgsign false` for the port work; the author has
  not yet toggled it — do so before the first commit, and the commit attribution line is
  `Co-Authored-By: Claude Opus 4.8 <noreply@anthropic.com>`).
- **Repo identity:** work on the fork `github.com/billsix/whitakers-words` (remotes: `github`/`origin`
  = billsix + the Pi box; `upstream` = mk270 — read-only). Cite the GitHub URL in committed docs.
- **License:** effectively public domain (Whitaker released program + data for any use); a Rust
  derivative, incl. a commercial C-ABI library, is fine — credit Whitaker/mk270.
- **Toolchain present:** rustc/cargo 1.99, gnat 16.2.1, gprbuild 26.0.0.

## Open questions (use discretion; decide when you reach the step)

1. The exact **typed-macron input scheme** for the normalization feature — options: none (just
   fold/strip, recommended for v1), a trailing mark (`a=`→ā), or doubling (`aa`→ā). v1: lowercase +
   strip-diacritics + `v→u`/`j→i` + `æ/œ`; revisit if the maintainer wants typed macrons.
2. **C-ABI serialization** of parse results — a flat C struct array vs a serialized string (JSON) the
   caller parses. Lean: a stable JSON string first (simplest ABI), add a struct view later if needed.
3. Whether to **vendor the data files into the crate** (`include_bytes!`) or read them from a datadir
   (like Ada's `WHITAKERS_WORDS_DATADIR`). Lean: datadir with a build-time default, for the offline/
   self-contained-image rule.
