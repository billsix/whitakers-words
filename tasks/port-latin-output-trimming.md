# Port the Ada Latin output sweep (ordering, trimming, `*`) to Rust

**Status:** in progress
**Priority:** 2 **Difficulty:** 4
**Created:** 2026-12-13 (William Emerison Six <billsix@gmail.com>)
**Part of:** `tasks/port-ada-to-rust-core-library-and-cli.md` (its "Next action" item 1)

## BLUF

Port `List_Sweep` (`src/words_engine/words_engine-list_sweep.adb`) to the Rust engine: the
per-run ordering, the `Trim_Output` trim (`Allowed_Stem`, archaic and uncommon parses), the
`*` that `List_Stems` prints after a trimmed word, the compression pass, and the display
relabeling. Done = `10_aeneid`'s diff shrinks with no new kind of divergence, the four passing
fixtures still pass, and the gates are green.

## Plan

1. A `sweep` module: `list_sweep(db, parses) -> Swept { pa, trimmed }`.
2. Wire it between `Db::analyze` and `format_word` in the session and the C ABI; print `*`
   and the `UNKNOWN` line (`List_Unknowns`) as `List_Stems` does.
3. Measure `10_aeneid` before and after; add single-word regression tests from the Ada.
