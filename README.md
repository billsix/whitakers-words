WORDS
=====

William Whitaker's WORDS — a Latin-to-English dictionary with inflectional
morphology — originally in Ada, with a **Rust port** in progress under `rust/`.
The original author passed away in 2010; this is billsix's fork of
[mk270's cleaned-up version](https://github.com/mk270/whitakers-words)
([project website](http://mk270.github.io/whitakers-words/)).

The Rust port reimplements the engine as a reusable C-ABI library plus a thin CLI,
parsing the shipped text data directly; the Ada program is its reference oracle.
Status and plan: `tasks/port-ada-to-rust-core-library-and-cli.md`.

Quick start (container)
=======================

Fedora + podman/docker, one image with both toolchains. `[HOST]` targets:

    [HOST] $ make image        # build the image (Ada + Rust + C toolchains)
    [HOST] $ make ada-build    # build the Ada program + data -> bin/words
    [HOST] $ make ada-test     # run the Ada fixture tests
    [HOST] $ make rust-test    # build + test the Rust port
    [HOST] $ make check        # Rust gate: fmt --check + clippy -D warnings + test
    [HOST] $ make c-smoke      # build + run the C-ABI smoke test
    [HOST] $ make shell        # interactive shell in the container
    [HOST] $ make help         # list all targets

`make test` runs the Ada and Rust suites. `make format` runs rustfmt on `rust/`.

Building without the container
==============================

Ada (needs `gnat` + `gprbuild`):

    [HOST] $ make -f ada.mk all      # builds bin/words and regenerates data
    [HOST] $ make -f ada.mk test
    [HOST] $ bin/words                # interactive; or:  echo 'rem acu tetigisti' | bin/words

> On a Debian-like system: `sudo apt-get install gnat gprbuild`. GNAT versions
> before 4.9 link against a buggy 64-bit runtime and should be avoided.

Rust port (needs a Rust toolchain):

    [HOST] $ cd rust && cargo test                         # unit + doctests + fixture parity
    [HOST] $ cargo run -p words -- multa multusque          # analyze words
    [HOST] $ cargo run -p words                             # interactive, as the Ada words
    [HOST] $ printf '~E\ngrain\n\n\n' | cargo run -p words  # English-to-Latin lookup

The CLI finds the data files via `WHITAKERS_WORDS_DATADIR` (else it searches upward
for `INFLECTS.LAT`). The C ABI header is `rust/words-core/include/words.h`.

Documentation
=============

See `HOWTO.txt` and the
[project website](http://mk270.github.io/whitakers-words/operational.html).
`CLAUDE.md` describes the repo layout and the build/port conventions.

Contributing
============

Help maintaining the code is welcome; in particular it does not support vowel
length, so adjusting its lexicon of several thousand words may need a group of Latin
experts. If you contribute, please indicate your assent to redistributing your
contributions under the same terms as the existing software, to minimise future
copyright hassles.

Licensing
=========

WORDS, a Latin dictionary, by Colonel William Whitaker (USAF, Retired)

Copyright William A. Whitaker (1936-2010)

This is a free program, which means it is proper to copy it and pass it on to your
friends. Consider it a developmental item for which there is no charge. However,
just for form, it is Copyrighted (c). Permission is hereby freely given for any and
all use of program and data. You can sell it as your own, but at least tell me.

This version is distributed without obligation, but the developer would appreciate
comments and suggestions.

All parts of the WORDS system, source code and data files, are made freely available
to anyone who wishes to use them, for whatever purpose.
