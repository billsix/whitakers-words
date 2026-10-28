#!/bin/env bash
#
# Base package install for the whitakers-words image. Host-runnable: the Dockerfile
# sources it (under its dnf-cache mount), and it can also run on a bare Fedora host
# or guest to provision the same toolchains. Installs BOTH toolchains this repo
# builds with — Ada (gcc-gnat + gprbuild) and Rust (cargo/rustfmt/clippy) — plus
# gcc/clang (the C-ABI smoke test links libwords_core.a) and diffutils (the fixture
# harness compares with `diff -Z`).
#
# A single `dnf install` — its own exit status is the gate (safe by shape).

set -e

if ! command -v dnf >/dev/null 2>&1; then
    echo "01-install-base.sh: dnf not found; this script requires a Fedora/dnf host" >&2
    exit 1
fi

dnf install -y --skip-unavailable \
    cargo \
    clang \
    clippy \
    diffutils \
    findutils \
    gcc \
    gcc-gnat \
    gdb \
    git \
    gprbuild \
    make \
    man \
    man-db \
    nano \
    rust \
    rustfmt \
    sed \
    tmux \
    which
