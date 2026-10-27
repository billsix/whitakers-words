# Study Whitaker's WORDS, write reference docs, and assess porting the Ada to Rust (or Python/Go)

**Status:** recommendation DECIDED, superseded by the port task — the maintainer gave go-ahead
(2026-10-27) to port to **Rust** (library-first C-ABI core + text CLI). The language/scope decision
this study was to produce is settled, and the architecture/data-format/oracle notes it was to write up
now live in **`tasks/port-ada-to-rust-core-library-and-cli.md`** (the active work). Leave this doc as
the record of the options considered; don't re-run the study.
**Priority:** 6 **Difficulty:** 5
**Created:** 2026-10-24 (William Emerison Six <billsix@gmail.com>). Requested: "a new clone that I made,
study the source, make reference documents. I want to convert the ada program to rust, python, or
golang, determine if any or all of those are feasible. I'd prefer rust if it's feasible. If the work is
successful, I will push to github, as I want to remove the ada, but be able to make other programs, c
or C++ or native or web, that use it, and I think rust has a C abi."

## BLUF

Whitaker's WORDS is a ~28k-line Ada Latin dictionary/morphology engine. This task is to **study it,
write reference docs mapping its architecture, and produce a feasibility recommendation** for porting it
to **Rust** (preferred), Python, or Go — with the end goal of **removing the Ada** and exposing a
**reusable library with a C ABI** so native (C/C++) and web (WASM) programs can consume the engine.
The first read strongly favors **Rust**: it gives a natural `cdylib`/`staticlib` + C header (the stated
goal), a bonus WASM target, and a clean fit for the Ada data model — and crucially the port can **parse
the shipped plain-text data directly** and ignore Ada's `Direct_IO` binary format entirely. "Done" =
reference docs exist (architecture, data formats, the porting plan) and a written recommendation (which
language(s), in what order, with the conformance strategy). The actual port is a **follow-on task**
scaffolded from the recommendation.

## Context (read first)

- **Repo:** your fork `github.com/billsix/whitakers-words` (remote `github`), tracking upstream
  `github.com/mk270/whitakers-words` (remote `origin`). You added the `github` remote so this work has a
  home — put the port on your fork; upstream is read-only reference.
- **License (LICENCE.txt):** effectively public domain — Whitaker released program **and** data for any
  use ("sell it as your own… all parts… made freely available"). A derivative port in any language,
  including a commercial C-ABI library, is fully permitted; only courtesy is to credit Whitaker/mk270.
- **Architecture (verified 2026-10-24):** already a clean layered stack — favorable for a library port.
  - `src/latin_utils/` (foundation lib, 50 files) — the data model: `inflections_package.ads` (parts of
    speech, cases, tenses, `Stem_Type`, `Meaning_Type`), `dictionary_package.ads` (the `Dictionary_Entry`
    variant record), `strings_package`, `config`.
  - `src/support_utils/` (23 files) — `word_support_package` (stem/index file access), `addons_package`
    (ADDONS.LAT), `uniques_package` (UNIQUES.LAT).
  - `src/words_engine/` (25 files) — the engine: `parse.adb` (~1,239 LOC), `word_package.adb` (~1,956
    LOC, dictionary/stem search), `list_package.adb` (~1,120 LOC, output formatting), `tricks.adb`
    (~1,077 LOC, orthographic heuristics — **the fidelity-risk hotspot**), English support, Roman
    numerals.
  - `src/commands/` + `src/tools/` — the executables. User-facing program: `words`; `make*` programs are
    the data-compiler pipeline. `latin_utils`/`support_utils`/`words_engine` are GNAT **library
    projects** already.
- **The data crux (and why it's benign):** shipped source data is **plain ASCII text** (`DICTLINE.GEN`
  ~6.1 MB fixed-column, ~39k entries; `INFLECTS.LAT`, `ADDONS.LAT`, `UNIQUES.LAT`). The binary
  `*.GEN`/`*.SEC` runtime files are `Ada.Direct_IO` **native-record images regenerated from the text** by
  the `make*` tools — a build cache, **not** a format to reverse-engineer. **No `pragma Pack`, no
  representation clauses, no `Unchecked_Conversion` in `src/`** — so a port can **skip the binary format
  and parse the text directly**. The real porting surface is (a) the ~35 fixed-column `*_io` text parsers
  (mechanical) and (b) the engine logic (stem match, inflection, `tricks`, output formatting).
- **Conformance oracle:** `make test` runs `test/run-tests.sh` against fixtures in
  `test/{05_multusque,10_aeneid,20_ius,30_qualdupes,40_english}` comparing to `expected.txt` — a
  ready-made port-acceptance target. (Build is `gprbuild` via GNAT ≥ 4.9.)
- **Prior art to diff BEFORE building anything** (avoid redundant work):
  - Rust: **`github.com/cqb13/vocab-vault`** — a Rust Latin dictionary parser with two-way translation,
    recently active; likely a substantial head start. **Investigate first.** Also the `ldict` crate
    (data consumer, not a full engine).
  - Python: `github.com/blagae/whitakers_words` (most-cited Py3 reimpl; drops English→Latin + multi-word),
    `github.com/segetes/open_words` (Ada→Python, ~2017; from Luke Hollis's `ArchimedesDigital/open_words`).
  - TS: `github.com/Templar-Development/Open-Words-TS` (unmaintained; points to a Rust continuation).
  - mk270's own `prepare-for-api` / `pure-split-lib` / `3-split-out-library` branches already attempt
    library extraction — diff them.
  - Data-as-JSON: `whitaker-words-jsonisator` (reference for the parsed model).

## Per-language first read (Rust preferred)

- **Rust (recommended):** C-ABI library is best-in-class — `crate-type = ["cdylib","staticlib","rlib"]`
  + `extern "C"`/cbindgen gives `.so`/`.a`/`.dll` + a C header, exactly the stated goal; **bonus WASM**
  via `wasm-bindgen` (Ada can't offer this); data model maps cleanly (Ada variant records → Rust enums,
  fixed-length padded strings → `[u8; N]`/trimmed `String`, enums → `FromStr`). Cost: largest raw port
  effort; `tricks` + whitespace-exact output need careful 1:1 translation (the test fixtures gate it).
- **Python:** fastest to write and strong prior art exists, **but a clean reusable C-ABI library for
  native/C++ consumers is not natural** (embedding CPython / Nuitka / Cython) — poor fit for the "link it
  from C++" goal. Good for a CLI/web service only.
- **Go:** C-ABI possible via `-buildmode=c-shared`/`c-archive`, but every call drags the Go runtime+GC
  across cgo (heavier, less embeddable), and no comparable browser-WASM story. Middle option; weaker than
  Rust on the embed/web goal.

## Plan

1. **Reference docs** (`tasks/reference/`): an architecture map (the 3-library stack + engine modules,
   anchored), a **data-format doc** (fixed-column layout of `DICTLINE.GEN`/`INFLECTS.LAT`/`ADDONS.LAT`/
   `UNIQUES.LAT`, the text-vs-binary distinction), and a **porting-plan doc** (what to port in which
   dependency order, the `tricks` risk, the `test/` oracle).
2. **Prior-art assessment:** clone/read `cqb13/vocab-vault` and the Python reimpls; report how much is
   reusable vs. a from-scratch port, and whether starting from vocab-vault beats a clean port.
3. **Feasibility recommendation:** which language(s), in what order, the C-ABI/WASM surface design, and
   the conformance strategy (run the Ada to regenerate expected outputs as a differential oracle — see
   the maintainer's "porting with an output oracle" convention).
4. **Scaffold the follow-on port task** from the recommendation (`proposed — needs go-ahead`), so the
   recommendation isn't stranded.

## Decisions (maintainer, 2026-10-24)

- **Scope = study + reference docs + recommendation ONLY.** The actual port is a separate follow-on
  task, created from this task's recommendation once the **language and the scope of the goal are
  decided**. This task must end with that recommendation and a scaffolded (`proposed`) follow-up.
- **Rust is the preferred target**, but the study should assess all three enough to make an honest
  recommendation (the first read already favors Rust on the C-ABI + WASM + model-fit grounds).

## Open questions (for the recommendation / to settle when the follow-up port task is scoped — NOT blocking this study)

These are the decisions the follow-up port task will need; the study should surface options and a
recommendation for each rather than pre-committing now:

1. **`tricks.adb` fidelity bar.** The orthographic heuristics (~1,077 LOC) are the riskiest for output
   parity — propose **byte-identical** output to the Ada `words` (via the `test/` fixtures + a
   differential oracle) as the acceptance bar, or argue "functionally equivalent parses" if byte parity
   proves impractical. Recommendation leaning: byte-identical on the fixtures (you have them).
2. **Library-first vs. CLI-first.** The stated end goal is a reusable C-ABI/WASM library with thin
   consumers — recommend porting to the **library boundary from the start** (avoids a later re-carve);
   confirm in the follow-up.
3. **Keep the data files as-is.** Plan is to parse the shipped text data (`DICTLINE.GEN` ~6.1 MB etc.)
   directly as the single source of truth, building the port's own index/cache at startup, and drop the
   Ada `make*` binary pipeline. Flag in the recommendation.
