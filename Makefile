# Datenwissenschaften Suite: run, test and check the apps. Calls the project's own tools (npm, Tauri CLI, cargo).
# Works with make from cmd or PowerShell (e.g. `winget install ezwinports.make`).

.PHONY: install-deps kami sumi toki tomo yagura yagura-sample tsugi tsugi-sample build test check fmt lint secrets dist install

install-deps:   ## locked npm install for every app, and the pre-push secret scan
	git config core.hooksPath .githooks
	cd apps/kami && npm ci
	cd apps/sumi && npm ci
	cd apps/toki && npm ci
	cd apps/tomo && npm ci
	cd apps/yagura && npm ci
	cd apps/tsugi && npm ci

kami:           ## start Kami from source (debug build, never self-updates)
	cd apps/kami && npm run start

sumi:           ## start Sumi from source (debug build, never self-updates)
	cd apps/sumi && npm run start

toki:           ## start Toki from source (debug build, never self-updates)
	cd apps/toki && npm run start

tomo:           ## start Tomo from source (debug build, test mode until sections are switched on)
	cd apps/tomo && npm run start

yagura:         ## start Yagura from source (debug build, never self-updates)
	cd apps/yagura && npm run start

yagura-sample: export YAGURA_CONFIG = $(CURDIR)/apps/yagura/sample/config
yagura-sample:  ## start Yagura from source on a freshly made synthetic evidence folder, with its own settings
	cargo run --locked -p yagura-core --example sample -- apps/yagura/sample
	cd apps/yagura && npm run start

tsugi:          ## start Tsugi from source (debug build, never self-updates)
	cd apps/tsugi && npm run start

tsugi-sample: export TSUGI_CONFIG = $(CURDIR)/apps/tsugi/sample
tsugi-sample:   ## start Tsugi from source with its own setting, so it asks for a folder of its own
	cd apps/tsugi && npm run start

build:          ## bundle every renderer into apps/*/dist
	cd apps/kami && npm run build
	cd apps/sumi && npm run build
	cd apps/toki && npm run build
	cd apps/tomo && npm run build
	cd apps/yagura && npm run build
	cd apps/tsugi && npm run build

test:           ## Gherkin acceptance suite, unit tests and the editor's table test
	cargo test --workspace --locked
	cd apps/sumi && node src/editor/tables.test.mjs
	node apps/tsugi/src/merge.test.mjs
	node apps/tsugi/src/goals.test.mjs
	node shared/i18n.test.mjs

fmt:            ## format the Rust code
	cargo fmt --all

lint:           ## Clippy on all crates, warnings are errors
	cargo clippy --workspace --locked --all-targets -- -D warnings

# The pre-push hook runs this, so nothing reaches the public repo unscanned. A missing gitleaks fails
# like a finding. CI scans again with the same pinned version (8.30.1), but only after the push.
secrets:        ## Gitleaks over the whole history
	gitleaks git . --redact --no-banner

check: build    ## everything CI runs
	cargo fmt --all --check
	$(MAKE) lint
	$(MAKE) test

# Signs the update artifacts: needs TAURI_SIGNING_PRIVATE_KEY (key path or contents) and TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
# Tomo's installer carries the SYSTEM updater (suite-update.exe), so that is built first.
dist:           ## every Windows installer plus update signatures in target/release/bundle/nsis
	cargo build --release --locked -p suite-machine-update
	cd apps/kami && npm run dist
	cd apps/sumi && npm run dist
	cd apps/toki && npm run dist
	cd apps/yagura && npm run dist
	cd apps/tsugi && npm run dist
	cd apps/tomo && npm run dist

install: dist   ## build and install every app for all users, silently (from an admin shell)
	powershell -NoProfile -Command "Get-ChildItem target/release/bundle/nsis/*-setup.exe | ForEach-Object { Start-Process $$_.FullName '/S /AllUsers' -Wait }"
