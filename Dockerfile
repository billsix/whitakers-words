FROM registry.fedoraproject.org/fedora:45

# Fedora-45 + podman, the usual per-project container template. This image carries
# BOTH toolchains this repo builds with: Ada (gcc-gnat + gprbuild) for the original
# program, and Rust (cargo + rustfmt + clippy) for the port under rust/. clang/gcc
# are here so the C-ABI smoke test (rust/words-core/examples/c_smoke) can link
# libwords_core.a. No build runs at image time: the image holds the toolchains, and
# the project's own source is built from the bind-mounted tree by the `make` targets
# (the Ada build also mutates the repo, regenerating the *.GEN/*.SEC data). The Rust
# workspace has no third-party crates, so nothing needs fetching for offline use.

RUN --mount=type=cache,target=/var/cache/libdnf5 \
    --mount=type=cache,target=/var/lib/dnf \
    sed -i -e "s@tsflags=nodocs@#tsflags=nodocs@g" /etc/dnf/dnf.conf && \
    echo "keepcache=True" >> /etc/dnf/dnf.conf && \
    dnf upgrade -y

# Build-only scripts are bind-mounted into the RUN that executes them, not copied into
# the image. One mount per script, with no relabel option (github.com/billsix/runClaudeInContainer
# tasks/reference/build-time-bind-mounts-for-install-scripts.md).

# The base packages; see entrypoint/01-install-base.sh (host-runnable on bare Fedora).
RUN --mount=type=bind,source=entrypoint/01-install-base.sh,target=/usr/local/bin/01-install-base.sh \
    --mount=type=cache,target=/var/cache/libdnf5 \
    --mount=type=cache,target=/var/lib/dnf \
    /usr/local/bin/01-install-base.sh

# mdformat, the Markdown formatter `make format` runs (entrypoint/format-markdown.sh), in its own
# pinned venv: github.com/billsix/runClaudeInContainer tasks/reference/soft-line-length.md.
RUN --mount=type=bind,source=entrypoint/install-mdformat.sh,target=/usr/local/bin/install-mdformat.sh \
    --mount=type=bind,source=entrypoint/mdformat-requirements.txt,target=/usr/local/bin/mdformat-requirements.txt \
    /usr/local/bin/install-mdformat.sh

COPY entrypoint/dotfiles/.extrabashrc /root/.extrabashrc
RUN echo "source ~/.extrabashrc" >> ~/.bashrc

# No ENTRYPOINT: every `make` target passes --entrypoint /bin/bash and runs a
# bind-mounted script (shell.sh / format.sh) explicitly.
