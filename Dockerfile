FROM registry.fedoraproject.org/fedora:44

# Fedora-44 + podman, the usual per-project container template. This image carries
# BOTH toolchains this repo builds with: Ada (gcc-gnat + gprbuild) for the original
# program, and Rust (cargo + rustfmt + clippy) for the port under rust/. clang/gcc
# are here so the C-ABI smoke test (rust/words-core/examples/c_smoke) can link
# libwords_core.a. No build runs at image time — the Ada build mutates the repo
# (it regenerates the *.GEN/*.SEC data) and needs WORD.MDV, so building is left to
# the `make ada-build` / `make rust-build` targets against the mounted tree.

RUN --mount=type=cache,target=/var/cache/libdnf5 \
    --mount=type=cache,target=/var/lib/dnf \
    sed -i -e "s@tsflags=nodocs@#tsflags=nodocs@g" /etc/dnf/dnf.conf && \
    echo "keepcache=True" >> /etc/dnf/dnf.conf && \
    dnf upgrade -y

# Package installation lives in a host-runnable script so the same toolchain can be
# provisioned on a bare Fedora host/guest, not only in this build; see entrypoint/01-install-base.sh.
COPY entrypoint/01-install-base.sh /usr/local/bin/
RUN --mount=type=cache,target=/var/cache/libdnf5 \
    --mount=type=cache,target=/var/lib/dnf \
    /usr/local/bin/01-install-base.sh

COPY entrypoint/dotfiles/.extrabashrc /root/.extrabashrc
RUN echo "source ~/.extrabashrc" >> ~/.bashrc

# No ENTRYPOINT: every `make` target passes --entrypoint /bin/bash and runs a
# bind-mounted script (shell.sh / format.sh) explicitly.
