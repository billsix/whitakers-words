# Add GitHub Actions checks for the Rust port, as thin wrappers over the Makefile

**Status:** proposed — after `tasks/conform-to-container-template-contract.md`

**Priority:** 3

**Difficulty:** 3

**Created:** 2026-12-13 (William Emerison Six <billsix@gmail.com>)

**Depends on:** `tasks/conform-to-container-template-contract.md` (the Makefile it
wraps)

## BLUF

Add a `checks.yml` workflow in the style of github.com/billsix/geometricalgebra and
github.com/billsix/Programming3DComputerGraphics: each job checks out and runs one or
two `make` targets, which build the image and run the gate inside it. Add the
`check-format` and `ci-local` targets the contract pairs with CI. Done means the
workflow covers format, the Rust gate, both test suites and the C smoke test, and
`make ci-local` reports every job PASS.

## Context (read first)

- The models: geometricalgebra and Programming3DComputerGraphics
  `.github/workflows/checks.yml`. The principle, from their header comment: "CI is a
  THIN WRAPPER over the make/Dockerfile system. Each job is just `checkout` ->
  `make <target>`; all logic lives in the Makefile, so the same command runs locally."
  `CONTAINER_CMD` picks podman, else docker, so the same target runs on the
  `ubuntu-latest` runner (Docker) and on the maintainer's host (podman).
- The contract (github.com/billsix/dotfiles
  `.ai-coding-conventions.personal.template.md`): `check-format: format` then
  `git diff --exit-code`; `ci-local` runs the vendored `tools/ci_local.py`
  (byte-identical to github.com/billsix/runClaudeInContainer
  `tasks/reference/ci_local.py`), which reads the workflow files and runs every
  all-`make` step with no layer cache.
- The existing `.github/workflows/ci.yml` and `build-platforms.yml` are upstream's
  (github.com/mk270/whitakers-words): they build and test the Ada natively on Linux,
  macOS and Windows. They stay as they are.

## Plan

1. `Makefile`: `check-format` (`format`, then `git diff --exit-code`) and `ci-local`.
2. Vendor `tools/ci_local.py`.
3. `.github/workflows/checks.yml`: jobs `format` (`make check-format`), `rust`
   (`make check`, `make c-smoke`), `test` (`make test`: the Ada fixtures, then
   `cargo test`).
4. Run `make ci-local`; record its summary here.
5. `CLAUDE.md`: the CI paragraph.

## Decisions

(Under the maintainer's "use your discretion", 2026-12-13.)

- **Checks only, no release workflow.** The models' release jobs publish a book or a
  package; this project publishes neither.
- **`checkout@v5`**, as the models pin it.
