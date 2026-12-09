.PHONY: build dev check fmt test

## Build release -> dist/ (AppImage + binaire lancéable, voir scripts/build-release.sh)
build:
	./scripts/build-release.sh

## Lance l'app en mode dev (frontend Vite + backend Tauri)
dev:
	cd app && npm run tauri dev

## Formate le code Rust
fmt:
	cargo fmt --all

## Tout vérifier : format, clippy (zéro warning), tests Rust, svelte-check
check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	npm --prefix app run check

## Tests Rust uniquement
test:
	cargo test --workspace
