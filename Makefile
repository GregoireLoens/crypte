.PHONY: build dev check fmt test install update uninstall test-install security interop fuzz

## Build release -> dist/ (AppImage + binaire lancéable, voir scripts/build-release.sh)
build:
	./scripts/build-release.sh

## Installe Crypte depuis dist/ (build d'abord si dist/ est vide) — voir scripts/install.sh
## --force : réinstaller même si la version installée est déjà la même (sinon
## « make install » ne ferait rien après un rebuild sans changement de version).
install:
	@ls dist/*.AppImage >/dev/null 2>&1 || $(MAKE) build
	./scripts/install.sh --from-build --force

## Met à jour depuis les sources : rebuild complet puis réinstallation
update:
	$(MAKE) build
	./scripts/install.sh --from-build --force

## Désinstalle Crypte (binaire, menu, icône, config — les coffres .kdbx restent intacts)
uninstall:
	./scripts/install.sh --uninstall

## Lance l'app en mode dev (frontend Vite + backend Tauri)
dev:
	cd app && npm run tauri dev

## Formate le code Rust
fmt:
	cargo fmt --all

## Tout vérifier : format, clippy (zéro warning), tests Rust, svelte-check, tests d'installation
check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	npm --prefix app run check
	./scripts/test-install.sh

## Tests Rust uniquement
test:
	cargo test --workspace

## Tests sandbox du script d'installation (aucun réseau, voir scripts/test-install.sh)
test-install:
	./scripts/test-install.sh

## Contrôles de sécurité : cargo audit + cargo deny + tests sécurité + interop KeePassXC
security:
	./scripts/security-check.sh

## Interopérabilité KDBX avec KeePassXC (keepassxc-cli requis)
interop:
	./scripts/test-interop.sh

## Fuzzing KDBX (nightly + cargo-fuzz requis ; FUZZ_SECONDS=60 par défaut)
fuzz:
	./scripts/fuzz.sh
