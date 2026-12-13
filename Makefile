.DEFAULT_GOAL := help

# ============================================================================
#  Container orchestrator for Whitaker's WORDS. Builds an image with BOTH
#  toolchains and runs the Ada program and the Rust port inside ephemeral
#  containers. The native Ada build lives in ada.mk (CI invokes that directly);
#  the Rust workspace is under rust/.
#
#    make image        build the OCI image (both toolchains)
#    make shell        interactive shell in an ephemeral container
#    make shell-exec   run a script or command in the container (no TTY)
#    make ada-build    build the Ada program + data (ada.mk `all`), in-container
#    make ada-test     run the Ada fixture tests (ada.mk `test`), in-container
#    make rust-build   cargo build the Rust workspace, in-container
#    make rust-test    cargo test the Rust workspace, in-container
#    make check        fmt --check + clippy -D warnings + test (the gate)
#    make format       rustfmt the port, mdformat the Markdown
#    make check-format (CI) format, then fail if anything changed
#    make ci-local     run every CI job's make commands locally, images fresh
#    make c-smoke      build + run the C-ABI smoke test
#    make test         ada-test then rust-test
# ============================================================================

CONTAINER_CMD ?= $(shell command -v podman >/dev/null 2>&1 && echo podman || echo docker)
CONTAINER_NAME = whitakers-words

# In-container mount point for the whole repo.
REPO_MOUNT = /whitakers-words

# Extra flags for every container `run`. Auto-set when running nested inside a
# runClaudeInContainer/runCrushInContainer sandbox (which exports NESTED_PODMAN=1,
# making --cgroups=disabled apply so podman-in-podman works); empty — and
# byte-identical behavior — on a normal host. On `run` lines only, never `build`
# (podman build rejects --cgroups). Overridable:
#   make shell PODMAN_RUN_FLAGS='--cgroups=disabled --network=host'
PODMAN_RUN_FLAGS ?= $(if $(filter 1,$(NESTED_PODMAN)),--cgroups=disabled)

# The host's tmux and git configs, mounted when they exist (the readlink -f follows
# a symlinked dotfile to the real file).
TMUX_FILE := $(HOME)/.tmux.conf
TMUX_REAL_PATH := $(shell readlink -f $(TMUX_FILE))
TMUX_MOUNT := $(shell if [ -f $(TMUX_REAL_PATH) ]; then echo "-v $(TMUX_REAL_PATH):/root/.tmux.conf:Z" ; fi)
GITCONFIG_FILE := $(HOME)/.gitconfig
GITCONFIG_REAL_PATH := $(shell readlink -f $(GITCONFIG_FILE))
GITCONFIG_MOUNT := $(shell if [ -f $(GITCONFIG_REAL_PATH) ]; then echo "-v $(GITCONFIG_REAL_PATH):/root/.gitconfig:Z" ; fi)

# Mount the whole repo (the Ada build writes bin/ + *.GEN; Rust writes rust/target)
# plus the entrypoint scripts. ":Z" relabels for SELinux on a host; in a sandbox
# that runs label=disable it is a no-op.
FILES_TO_MOUNT = -v $(CURDIR):$(REPO_MOUNT):Z \
                 -v ./entrypoint/shell.sh:/usr/local/bin/shell.sh:Z \
                 -v ./entrypoint/format.sh:/usr/local/bin/format.sh:Z \
                 -v ./entrypoint/dotfiles/.extrabashrc:/root/.extrabashrc:Z \
                 $(TMUX_MOUNT) \
                 $(GITCONFIG_MOUNT)

# Shared container invocation for the non-interactive delegating targets.
SHELL_RUN_FLAGS = --entrypoint /bin/bash $(FILES_TO_MOUNT)

# Run a command inside an ephemeral container at the repo root.
#   $(1) = the shell command line to run
define in_container
	$(CONTAINER_CMD) run $(PODMAN_RUN_FLAGS) --rm $(SHELL_RUN_FLAGS) \
		$(CONTAINER_NAME) /usr/local/bin/shell.sh -c 'cd $(REPO_MOUNT) && $(1)'
endef

.PHONY: all
all: shell ## Build the image and get a shell in it

.PHONY: image
image: ## Build the podman/docker image (Ada + Rust + C toolchains)
	$(CONTAINER_CMD) build -t $(CONTAINER_NAME) .

.PHONY: shell
shell: image ## Interactive shell in an ephemeral container (repo mounted)
	$(CONTAINER_CMD) run $(PODMAN_RUN_FLAGS) -it --rm $(SHELL_RUN_FLAGS) \
		$(CONTAINER_NAME) /usr/local/bin/shell.sh

# First recipe line of a target that runs in the image and must not build it: say
# what to run when the image is absent.
REQUIRE_IMAGE = @$(CONTAINER_CMD) image exists $(CONTAINER_NAME) || \
	{ echo "no '$(CONTAINER_NAME)' image: run 'make image' first"; exit 2; }

# The shell-exec payload: run CMD, or the repo-relative SCRIPT, from the repo root.
SHELL_EXEC_ARGS = -c 'cd $(REPO_MOUNT) && $(if $(CMD),$(CMD),exec bash $(SCRIPT))'

.PHONY: shell-exec
shell-exec: ## Run a script/command in the container env (no TTY): make shell-exec SCRIPT=path | CMD='...'
	$(if $(strip $(SCRIPT)$(CMD)),,$(error usage: make shell-exec SCRIPT=<repo-relative path> | CMD="..."))
	$(REQUIRE_IMAGE)
	$(CONTAINER_CMD) run $(PODMAN_RUN_FLAGS) --rm $(SHELL_RUN_FLAGS) \
		$(CONTAINER_NAME) /usr/local/bin/shell.sh $(SHELL_EXEC_ARGS)

.PHONY: ada-build
ada-build: image ## Build the Ada program + data (ada.mk all) in the container
	$(call in_container,make -f ada.mk all)

.PHONY: ada-test
ada-test: image ## Run the Ada fixture tests (ada.mk test) in the container
	$(call in_container,make -f ada.mk test)

.PHONY: rust-build
rust-build: image ## cargo build the Rust workspace in the container
	$(call in_container,cd rust && cargo build)

.PHONY: rust-test
rust-test: image ## cargo test the Rust workspace in the container
	$(call in_container,cd rust && cargo test)

.PHONY: check
check: image ## Rust gate: fmt --check + clippy -D warnings + cargo test (all targets)
	$(call in_container,cd rust && cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test)

.PHONY: format
format: image ## Format the Rust sources (rustfmt) and the Markdown (mdformat)
	$(CONTAINER_CMD) run $(PODMAN_RUN_FLAGS) --rm $(SHELL_RUN_FLAGS) \
		$(CONTAINER_NAME) /usr/local/bin/format.sh

.PHONY: check-format
check-format: format ## (CI) run format, then fail if it changed any tracked file
	git diff --exit-code

# The upstream workflows (ci.yml, build-platforms.yml) build the Ada natively, so
# their steps need gnat and gprbuild on the host running this.
.PHONY: ci-local
ci-local: ## (local only) Run every CI job's make commands, images built fresh (CACHED=1 reuses the cache)
	python3 tools/ci_local.py $(if $(filter 1,$(CACHED)),--cached)

.PHONY: c-smoke
c-smoke: image ## Build + run the C-ABI smoke test against libwords_core.a
	$(call in_container,cd rust && cargo build && ./words-core/examples/c_smoke/build.sh)

.PHONY: test
test: ada-test rust-test ## Run both the Ada and Rust test suites

.PHONY: clean
clean: image ## Clean both builds (ada.mk clean + cargo clean)
	$(call in_container,make -f ada.mk clean && cd rust && cargo clean)

.PHONY: image-export
image-export: ## Export the OCI image to a timestamped tar in the repo root
	$(CONTAINER_CMD) save $(CONTAINER_NAME) -o $(CONTAINER_NAME)-$(shell date +%m-%d-%Y_%H-%M-%S).tar

.PHONY: image-import
image-import: ## Import an OCI image tar: make image-import FILE=foo.tar
	$(CONTAINER_CMD) load -i $(FILE)

.PHONY: help
help:
	@grep --extended-regexp '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-30s\033[0m %s\n", $$1, $$2}'
