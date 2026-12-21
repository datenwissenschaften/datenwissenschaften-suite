# Writer: run, test and check. Calls the project's own tools (npm, Tauri CLI, cargo).
# Works with make from cmd or PowerShell (e.g. `winget install ezwinports.make`).

MANIFEST = --manifest-path src-tauri/Cargo.toml

.PHONY: run build test check fmt lint dist install

run:            ## start Writer from source (debug build)
	npm run start

build:          ## bundle the renderer into dist/
	npm run build

test:           ## Gherkin acceptance suite and unit tests of the core rules
	cargo test $(MANIFEST) --locked -p writer-core
	node src/editor/tables.test.mjs

fmt:            ## format the Rust code
	cargo fmt $(MANIFEST) --all

lint:           ## Clippy on all crates, warnings are errors
	cargo clippy $(MANIFEST) --locked --workspace --all-targets -- -D warnings

check: build    ## everything CI would run
	cargo fmt $(MANIFEST) --all --check
	$(MAKE) lint
	$(MAKE) test

dist:           ## Windows installer in src-tauri/target/release/bundle/nsis
	npm run dist

install: dist   ## build and install for the current user, silently
	powershell -NoProfile -Command "& (Get-ChildItem src-tauri/target/release/bundle/nsis/*-setup.exe | Select-Object -First 1).FullName /S"
