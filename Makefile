.PHONY: all help dev run run-release build build-release test test-verbose bench check lint fmt fmt-fix clean install icon bundle bundle-linux dmg release release-linux notarize ui-smoke ui-e2e release-prep release-tag release-dry-run

# Keep in sync with crates/*/Cargo.toml, resources/Info.plist and packaging/arch/PKGBUILD
VERSION := 0.2.2

# Terminal colors
CYAN    := \033[36m
GREEN   := \033[32m
YELLOW  := \033[33m
RESET   := \033[0m
BOLD    := \033[1m

## Default target
all: test build

## Display help message
help:
	@echo "$(BOLD)Lumina - Zero-Latency Local-First Media Manager$(RESET)"
	@echo "Usage: make $(CYAN)<target>$(RESET)\n"
	@echo "$(BOLD)Development Targets:$(RESET)"
	@echo "  $(CYAN)dev$(RESET)           Run the Lumina GPUI application in debug mode"
	@echo "  $(CYAN)run$(RESET)           Alias for 'dev'"
	@echo "  $(CYAN)run-release$(RESET)   Run the Lumina GPUI application in optimized release mode"
	@echo ""
	@echo "$(BOLD)Build Targets:$(RESET)"
	@echo "  $(CYAN)build$(RESET)         Build all workspace crates in debug mode"
	@echo "  $(CYAN)build-release$(RESET) Build all workspace crates with full optimizations (--release)"
	@echo "  $(CYAN)check$(RESET)         Fast workspace typecheck (cargo check)"
	@echo "  $(CYAN)clean$(RESET)         Remove build artifacts and target directory"
	@echo ""
	@echo "$(BOLD)Testing & Benchmarking:$(RESET)"
	@echo "  $(CYAN)test$(RESET)          Run all unit and integration tests across the workspace"
	@echo "  $(CYAN)test-verbose$(RESET)  Run all tests with live stdout (--nocapture)"
	@echo "  $(CYAN)bench$(RESET)         Execute performance benchmarks (ingest, seeks, smart albums, scale)"
	@echo ""
	@echo "$(BOLD)Code Quality:$(RESET)"
	@echo "  $(CYAN)lint$(RESET)          Run Clippy linter across workspace"
	@echo "  $(CYAN)fmt$(RESET)           Check code formatting"
	@echo "  $(CYAN)fmt-fix$(RESET)       Automatically format all Rust source files"
	@echo ""
	@echo "$(BOLD)Releasing:$(RESET)"
	@echo "  $(CYAN)release-dry-run$(RESET) Print current/next version and what a bump would change"
	@echo "  $(CYAN)release-prep$(RESET)    Bump the version (BUMP=major|minor|patch, default patch) and print the release steps"
	@echo "  $(CYAN)release-tag$(RESET)     Create and push the release tag for the merged bump (see RELEASING.md)"
	@echo "  $(CYAN)release$(RESET)         Build the macOS zip + DMG locally"
	@echo "  $(CYAN)notarize$(RESET)        Sign, notarize, staple and package the macOS app"

## Run GPUI native desktop application in debug mode
dev:
	@test -f "$$LUMINA_YT_DLP" || test -x target/debug/yt-dlp || test -x /opt/homebrew/bin/yt-dlp || test -x /usr/local/bin/yt-dlp || command -v yt-dlp >/dev/null 2>&1 || echo "note: no download helper found; run 'make bundle-deps' to add the pinned one."
	cargo run -p lumina-ui-gpui --bin Lumina

## Alias for dev
run: dev

## Run GPUI native desktop application in release mode
run-release:
	cargo run --release -p lumina-ui-gpui --bin Lumina

## Build all workspace crates in debug mode
build:
	cargo build --workspace

## Build all workspace crates in release mode
build-release:
	cargo build --release --workspace

## Fast typecheck
check:
	cargo check --workspace

## Run all workspace unit and integration tests
test:
	cargo test --workspace

## Run all tests with live console output
test-verbose:
	cargo test --workspace -- --nocapture

## Run performance benchmarks and scale gates
bench:
	cargo test -p lumina-core --test benchmark_test -- --include-ignored --nocapture --test-threads=1

## Launch the real app window and verify it appears (permission-light smoke test)
ui-smoke:
	./scripts/live_ui_smoke.sh

## Drive the real app window with OS-level input (needs Accessibility permission)
ui-e2e:
	./scripts/live_ui_automation.sh

## Lint workspace with Clippy
lint:
	cargo clippy --workspace --all-targets --all-features

## Check code formatting
fmt:
	cargo fmt --all -- --check

## Format code
fmt-fix:
	cargo fmt --all

## Rebuild the macOS app icon (.icns) from the committed iconset (macOS only).
## The source artwork is resources/brand/lumina-icon.svg.
icon:
	iconutil -c icns resources/brand/Lumina.iconset -o resources/Lumina.icns

## Fetch the pinned, checksum-verified yt-dlp and ffmpeg and place them next to the dev binaries
bundle-deps:
	./scripts/fetch_yt_dlp.sh
	./scripts/fetch_ffmpeg.sh
	mkdir -p target/debug target/release
	cp target/deps/yt-dlp target/deps/ffmpeg target/debug/
	cp target/deps/yt-dlp target/deps/ffmpeg target/release/

## Package macOS Application Bundle (universal when targets installed)
bundle:
	./scripts/build_release.sh

## Build distributable DMG + zip with checksums
dmg: release
release:
	./scripts/package_release.sh

# Build a native Debian package (requires Linux and dpkg-deb).
bundle-linux release-linux:
	./scripts/package_linux.sh

## Bundle, sign (Developer ID), notarize + staple, then package
notarize:
	LUMINA_NOTARIZE=1 ./scripts/package_release.sh

## Clean cargo build artifacts
clean:
	cargo clean

# --- Release ---------------------------------------------------------------
# The release procedure in three steps (see RELEASING.md):
#   1. make release-prep BUMP=patch   bump and commit on a release branch
#   2. open and merge the PR          the version commit lands on main
#   3. make release-tag               tag the merged commit and push the tag
# Pushing the tag runs the release workflow; its gates and publish policy are
# described in RELEASING.md.

## Bump the version everywhere and print the next step (BUMP=major|minor|patch, default patch)
release-prep:
	@BUMP="$(or $(BUMP),patch)"; \
	set -e; \
	./scripts/version.sh bump "$$BUMP"; \
	NEW="$$(./scripts/version.sh current)"; \
	echo ""; \
	echo "Version is now $$NEW."; \
	echo "The bump is the only change; commit and push it on a release branch:"; \
	echo "  git checkout -b release/v$$NEW"; \
	echo "  git commit -am 'chore(release): v$$NEW'"; \
	echo "  git push -u origin release/v$$NEW"; \
	echo "Then open a PR to main. After it merges, run 'make release-tag'."

## Create and push the annotated tag for the current version (after the bump PR merged)
release-tag:
	@VERSION="$$(./scripts/version.sh current)"; \
	set -e; \
	NAME="v$$VERSION"; \
	if ! git merge-base --is-ancestor HEAD origin/main 2>/dev/null; then \
		echo "error: HEAD is not on origin/main; check out the merged main and retry" >&2; \
		exit 1; \
	fi; \
	./scripts/version.sh tag "$$VERSION" >/dev/null; \
	git push origin "$$NAME"; \
	echo "Pushed $$NAME; the release workflow builds and publishes per RELEASING.md."

## Print the current version, the next one for each part, and what a bump would change
release-dry-run:
	@VERSION="$$(./scripts/version.sh current)"; \
	echo "current version: $$VERSION"; \
	echo "next major:     $$(./scripts/version.sh next major)"; \
	echo "next minor:     $$(./scripts/version.sh next minor)"; \
	echo "next patch:     $$(./scripts/version.sh next patch)"; \
	echo ""; \
	echo "version files (must agree; 'make release-prep' rewrites all of them plus Cargo.lock):"; \
	./scripts/version.sh check >/dev/null 2>&1 \
		&& echo "  every file already agrees on $$VERSION" \
		|| { echo "  mismatch:"; ./scripts/version.sh check 2>&1 | sed 's/^/    /'; }; \
	echo ""; \
	echo "a bump would modify:"; \
	echo "  crates/lumina-core/Cargo.toml  crates/lumina-ui-gpui/Cargo.toml"; \
	echo "  resources/Info.plist (CFBundleShortVersionString, CFBundleVersion)  Makefile  packaging/arch/PKGBUILD  Cargo.lock"
