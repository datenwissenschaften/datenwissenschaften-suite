# Datenwissenschaften Suite: run, test and check both apps. Calls the project's own tools (npm, Tauri CLI, cargo).
# Works with make from cmd or PowerShell (e.g. `winget install ezwinports.make`).

.PHONY: install-deps kami sumi build test check fmt lint dist install

install-deps:   ## locked npm install for both apps
	cd apps/kami && npm ci
	cd apps/sumi && npm ci

kami:           ## start Kami from source (debug build, never self-updates)
	cd apps/kami && npm run start

sumi:           ## start Sumi from source (debug build, never self-updates)
	cd apps/sumi && npm run start

build:          ## bundle both renderers into apps/*/dist
	cd apps/kami && npm run build
	cd apps/sumi && npm run build

test:           ## Gherkin acceptance suite, unit tests and the editor's table test
	cargo test --workspace --locked
	cd apps/sumi && node src/editor/tables.test.mjs

fmt:            ## format the Rust code
	cargo fmt --all

lint:           ## Clippy on all crates, warnings are errors
	cargo clippy --workspace --locked --all-targets -- -D warnings

check: build    ## everything CI runs
	cargo fmt --all --check
	$(MAKE) lint
	$(MAKE) test

# Signs the update artifacts: needs TAURI_SIGNING_PRIVATE_KEY (key path or contents) and TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
dist:           ## both Windows installers plus update signatures in target/release/bundle/nsis
	cd apps/kami && npm run dist
	cd apps/sumi && npm run dist

install: dist   ## build and install both apps for the current user, silently
	powershell -NoProfile -Command "Get-ChildItem target/release/bundle/nsis/*-setup.exe | ForEach-Object { Start-Process $$_.FullName /S -Wait }"
