# Make doctests the default unit test in the Rust port

**Status:** proposed — after `tasks/add-github-ci-checks.md`

**Priority:** 4

**Difficulty:** 4

**Created:** 2026-12-13 (William Emerison Six <billsix@gmail.com>)

## BLUF

Study every module of `rust/words-core` and `rust/words`, add a doctest to each public
item that lacks an example, and move each `#[test]` that has a natural doc home into its
item's doc comment. Plain tests stay only for a reason the rule lists. Done means every
public function and method has an example that runs under `cargo test`, each remaining
`#[test]` has its reason recorded, and `make check` passes.

## Context (read first)

- The rule: github.com/billsix/runClaudeInContainer
  `tasks/reference/doctests-by-default.md`. A unit test is a doctest unless it needs
  fixtures or `#[should_panic]`, is tolerance-based or randomized, checks a type, has
  unstable output, or guards an internal invariant or a specific regression. Doctest
  bindings are annotated like the surrounding code. Hide pure setup with a leading `#`.
- Wiring exists: `make check` and `make rust-test` run `cargo test`, which runs `--doc`.
- Doctests can load the data with `words_core::engine::find_datadir()`: the doctest's
  cwd is the crate directory, and the search walks up to the repository root.
- State at the start (2026-12-13): 11 doctests and 18 `#[test]` unit tests in `src/`,
  plus the integration tests in `rust/words-core/tests/` (fixture parity, the sweep
  cases, the English index against the Ada `EWDSLIST.GEN`, the data-file counts). Those
  integration tests compare against the Ada oracle across whole files, so they stay
  plain tests (broad regressions).

## Plan

1. List the public items with and without examples, and every `#[test]`.
2. Per module: add the missing examples; migrate each `#[test]` that a doctest can
   cover, then delete it; record why the others stay.
3. `make check`, then the fixture measurement, as the regression check.

## Decisions

(Under the maintainer's "use your discretion", 2026-12-13.)

- Private helpers get no doctests: rustdoc cannot run an example against a private item,
  and making items public for a test would change the API.
- The `extern "C"` functions get no Rust doctests. Their example is the C smoke test
  (`rust/words-core/examples/c_smoke/`), which `make c-smoke` runs.
