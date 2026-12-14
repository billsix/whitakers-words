# whitakers-words

Whitaker's WORDS — a Latin dictionary + inflectional-morphology engine, originally by
Col. William Whitaker (d. 2010). This is billsix's fork of mk270's cleaned-up Ada
version (`github.com/mk270/whitakers-words`), where the engine is being **ported to
Rust** as a reusable C-ABI library + a thin CLI. The Ada program remains the reference
oracle for the port.

## Status

- **Ada (original):** builds with `gnat` + `gprbuild` via `ada.mk`; produces `bin/words`
  and the `make*` data tools, regenerating the `*.GEN`/`*.SEC` runtime data from the
  shipped text (`DICTLINE.GEN`, `INFLECTS.LAT`, `ADDONS.LAT`, `UNIQUES.LAT`). The 5
  `test/` fixtures pass. This is the **differential oracle** for the port.
- **Rust (port, under `rust/`):** in progress. A `words-core` library (parses the text
  data directly; no binary pipeline) + a `words` CLI + a C ABI. **Byte-parity bar =
  identical output to the Ada `bin/words` on the `test/` fixtures**
  (`diff -Z --strip-trailing-cr`, the harness in `test/run-tests.sh`). Currently
  `05_multusque`, `20_ius`, `30_qualdupes` and `40_english` (English-to-Latin, `~E`)
  pass on the Rust CLI; `10_aeneid` (needs pronouns, `esse`, tricks/syncope, prefixes)
  does not yet. Full plan + state: `tasks/port-ada-to-rust-core-library-and-cli.md`.

## Layout

- `src/` — the Ada sources (`latin_utils/`, `support_utils/`, `words_engine/`,
  `commands/`, `tools/`); the `.gpr` GNAT project files are at the root.
- `*.LAT`, `DICTLINE.GEN` — the shipped **text** data (source of truth for both builds).
  The `*.GEN`/`*.SEC` binary files are a build cache the Ada `make*` tools regenerate;
  they are gitignored.
- `rust/` — the Rust workspace: `words-core/` (lib: `types`/`records`/`data` parsers/
  `engine`/`sweep` (the Ada `List_Sweep`: ordering, trimming, `*`)/`format`/`english`
  (the `~E` index and search)/`session` (the interactive program: banner, prompts,
  `~E`/`~L`)/`cabi`; `tests/` incl. fixture parity, single-word sweep cases and the
  English index against the Ada `EWDSLIST.GEN`) and `words/` (CLI, a thin loop over
  `session`). The C header is `rust/words-core/include/words.h`; a C smoke test is in
  `rust/words-core/examples/c_smoke/`.
- `test/` — the fixtures (`NN_name/{input,expected}.txt`) + `run-tests.sh` +
  `ignore-top-and-tail`.
- `ada.mk` — the native Ada build (gnat/gprbuild). `Makefile` — the container
  orchestrator (below). `Dockerfile`, `entrypoint/` — the container.
- `tasks/` — in-flight work; `tasks/archive/<YYYY>/<MM>/<DD>/` for completed.

## Build / container workflow

Fedora-45 + podman, the usual per-project template (the contract is
github.com/billsix/dotfiles `.ai-coding-conventions.personal.template.md`). The root
`Makefile` is the orchestrator; the image carries both toolchains. `make help` lists
targets:

- `make image` — build the image (`whitakers-words`): gnat/gprbuild, rust/cargo/rustfmt/
  clippy, gcc/clang, mdformat. No build at image time (the Ada build mutates the repo).
- `make shell` — interactive ephemeral container, whole repo mounted at
  `/whitakers-words`. `make shell-exec CMD='...'` (or `SCRIPT=<repo-relative path>`)
  runs a command there without a terminal; it needs the image built already.
- `make ada-build` / `make ada-test` — the Ada program + data, then its fixtures
  (delegates to `ada.mk` inside the container).
- `make rust-build` / `make rust-test` — the Rust workspace (`cargo` inside the
  container).
- `make check` — the Rust gate: `cargo fmt --all --check` +
  `cargo clippy --all-targets -- -D warnings` + `cargo test`.
- `make c-smoke` — build + run the C-ABI smoke test (links `libwords_core.a`).
- `make test` — `ada-test` then `rust-test`.
- `make format` — rustfmt the port, then mdformat (88 columns, `.mdformat.toml`) over
  the tracked Markdown except the upstream `README.md`.

**Running outside the container:** the Ada build is `make -f ada.mk all` (needs
gnat/gprbuild); the Rust build is `cd rust && cargo test` (needs a Rust toolchain). The
CLI finds the data via `WHITAKERS_WORDS_DATADIR` (set to the repo root in the image),
else it searches upward for `INFLECTS.LAT`.

**CI** (`.github/workflows/`): `checks.yml` is this fork's, a thin wrapper over the
Makefile (jobs `format` → `make check-format`, `rust` → `make check` + `make c-smoke`,
`test` → `make test`; the runner builds the image with docker). `ci.yml` and
`build-platforms.yml` are upstream's native Ada builds and stay as upstream wrote them.
`make ci-local` runs every CI `make` step locally, each image built without the layer
cache (`CACHED=1` reuses it); the Ada steps need gnat/gprbuild on the host.

## Conventions

- **The Ada is the oracle.** Any port change is validated by byte-parity against
  `bin/words` on the fixtures (`diff -Z --strip-trailing-cr`), not by eyeballing. Build
  the oracle once with `make -f ada.mk all` (or `make ada-build`).
- **Rust port parses the shipped text data directly** and ignores the Ada binary
  `*.GEN`/`*.SEC` pipeline. The data-model enums mirror the Ada `.ads` files (`X`-first;
  `Display` emits the Ada token).
- **The Ada sources are upstream-maintained** — don't restyle them; the port is the
  active work. `make format` touches only `rust/` and this fork's Markdown.
- Fixed-width output lines are emitted un-trimmed on purpose: the fixture harness's
  `diff -Z` (diffutils 3.12) does not collapse trailing-space differences.
- **Tests locate the data at runtime** with `words_core::engine::find_datadir`
  (`WHITAKERS_WORDS_DATADIR`, else walk up from the cwd for `INFLECTS.LAT`), not via
  `env!("CARGO_MANIFEST_DIR")`. `make rust-test` reuses the host-built `rust/target/`
  (the repo is bind-mounted), so a baked compile-time absolute path points at the host
  path and fails in the container — resolve at runtime instead.
- **Rust style** is the maintainer's Rust coding standard
  (github.com/billsix/runClaudeInContainer `tasks/reference/rust-coding-standard.md`).
  `rust/rustfmt.toml` sets `max_width = 100`; `rust/Cargo.toml` pins `rust-version` and
  holds the lint gates in `[workspace.lints]` (`missing_docs`, `unsafe_op_in_unsafe_fn`,
  `rust_2018_idioms`, and clippy's `undocumented_unsafe_blocks`, `missing_errors_doc`,
  `missing_panics_doc`, `must_use_candidate`, `unwrap_used`), which `make check` turns
  into errors.
- **Unit tests are doctests by default** (github.com/billsix/runClaudeInContainer
  `tasks/reference/doctests-by-default.md`): every public item has a runnable example.
  Plain `#[test]`s remain only in `cabi` (the unsafe boundary's invariants) and in
  `rust/words-core/tests/` (whole-file regressions against the Ada).
- **Error strategy (Rust):** hand-written error types, no `thiserror`/`anyhow` (the
  library has no dependencies). The data parsers return `DataError` (file, line,
  message); `Db::load_from_dir` returns `io::Error`, wrapping a `DataError` as
  `InvalidData`; the CLI prints the error and exits 1, and treats a closed stdout
  (`BrokenPipe`) as success. The C ABI returns null on any error or caught panic.
- **Helpers that port a named Ada subprogram keep the Ada's nesting** (`Weed`,
  `Allowed_Stem` and the like stay at module level, like their Ada counterparts;
  Ada-local ones such as `Order_Parse_Array`'s `Compare` are nested functions). Helpers
  with no Ada counterpart are nested in their one caller unless they are dispatch arms.

## Tasks

Active work in `tasks/`; completed work moves to `tasks/archive/<YYYY>/<MM>/<DD>/`. The
port is tracked in `tasks/port-ada-to-rust-core-library-and-cli.md` (and the superseded
study, archived at
`tasks/archive/2026/12/13/port-ada-to-rust-feasibility-and-reference-docs.md`; its
findings are in `tasks/reference/ada-architecture-and-port-rationale.md`).
