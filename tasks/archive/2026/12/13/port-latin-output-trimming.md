# Port the Ada Latin output sweep (ordering, trimming, `*`) to Rust

**Created:** 2026-12-13 (William Emerison Six <billsix@gmail.com>). **Done:**
2026-12-13. **Part of:** `tasks/port-ada-to-rust-core-library-and-cli.md`

`rust/words-core/src/sweep.rs` ports `List_Sweep`
(`src/words_engine/words_engine-list_sweep.adb`), which the Ada runs between a word's
analysis and its output. `session::render_word` runs it between `Db::analyze` and
`format_word`, prints the `UNKNOWN` line (`List_Unknowns`) when no parse is left, and
appends `*` when the trim removed any, as `List_Stems` does. The C ABI's `words_render`
and `words_analyze_json` use the swept analyses too.

What was ported:

- **Run ordering** (`Order_Parse_Array`): the sweep walks the parses backwards, and each
  run of regular parses after a fix line (tackon, suffix) or at the start is
  bubble-sorted by the Ada `Compare`: dictionary kind descending, entry, quality, ending
  size. Its meaning test was left out: it is reached only for parses of one entry, whose
  meanings are equal.
- **The trim** under the default modes (`Trim_Output`, `Omit_Archaic`, `Omit_Uncommon`
  on; `Omit_Medieval`, `For_Word_List_Check` off): `Allowed_Stem` (bare 3 1 imperatives
  other than dic/duc/fac/fer, imperatives of the wrong tense or person, impersonals not
  in the 3rd person, deponent and semideponent forms of the wrong voice), then archaic
  (age A) and uncommon (frequency C or rarer) parses when the run has another reading.
- **Compression** (`Compress_Loop`) and the **display relabeling** (first-declension
  pronouns shown as variant 0 after being ordered by pronoun kind; conjugation 3 4 shown
  as 4 1).

Two fixes outside the sweep, found by comparing single words with the Ada:

- **Inflection order.** `makeinfl` builds each ending's list by prepending, so the Ada
  tries one ending's inflections in reverse file order, and the dedup keeps whichever
  comes first (`manis`: of the two NOM P `is` inflections, the Ada keeps the
  `3 3 ... B C` one). `Db`'s ending indexes now hold that order.
- **Output blocks.** `Cycle_Over_Pa` starts a block at every change of part of speech,
  and gives each adverb, preposition, conjunction or addon its own block.
  `format::group` had grouped only by entry, so an entry's VPAR lines printed before its
  dictionary form (`aequatis`).

Left out: the capitalized-abbreviation trim (the engine does not receive the word's
capitalization), and `Handle_Adverb`'s `Fix_Adverb` (12 "Converting ADJ to ADV" analyses
in `10_aeneid`; needs the PPP explanation output). Both are listed in the port task's
next actions.

Result: `10_aeneid` went from 5,436 to 3,194 differing lines (counted by
`tasks/adhoc/port-ada-to-rust-core-library-and-cli/measure-10-aeneid.sh`), and the lines
only the Rust prints from 2,055 to 603. The four passing fixtures still pass. Of the `*`
lines, 22 are still missing and 2 are extra. All 24 belong to words whose analyses
differ for other reasons (tricks, `esse`). `tests/sweep.rs` checks five words against
Ada captures (`rust/words-core/tests/sweep/`), written by a one-shot script (removed at
archive; it ran `bin/words <word> | tr -d '\r'` for each word). `make check` and
`make c-smoke` passed; the Ada was not changed.
