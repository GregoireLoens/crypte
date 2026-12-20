.PHONY: build dev check fmt test install update uninstall test-install test-ui test-e2e security interop fuzz sbom version-check contracts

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

## Tout vérifier : versions, contrats, format, clippy, tests, build et installation
check:
	node scripts/version.mjs check
	node scripts/test-contracts.mjs
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	npm --prefix app run check
	npm --prefix app run check:e2e
	npm --prefix app run test
	npm --prefix app run build
	./scripts/test-install.sh

## Vérifie les versions sans modifier les fichiers
version-check:
	node scripts/version.mjs check

## Vérifie les contrats commandes Tauri / TypeScript et les codes d'erreur
contracts:
	node scripts/test-contracts.mjs

## Tests Rust uniquement
test:
	cargo test --workspace

## Tests sandbox du script d'installation (aucun réseau, voir scripts/test-install.sh)
test-install:
	./scripts/test-install.sh

## Tests UI (Vitest + Testing Library + axe-core)
test-ui:
	npm --prefix app run test

## Tests E2E natifs (tauri-driver + WebKitWebDriver requis)
test-e2e:
	./scripts/test-e2e.sh

## Contrôles de sécurité : cargo audit + cargo deny + tests sécurité + interop KeePassXC
security:
	./scripts/security-check.sh

## Interopérabilité KDBX avec KeePassXC (keepassxc-cli requis)
interop:
	./scripts/test-interop.sh

## Fuzzing KDBX (nightly + cargo-fuzz requis ; FUZZ_SECONDS=60 par défaut)
fuzz:
	./scripts/fuzz.sh

## SBOM CycloneDX de l'application dans dist/ (cargo-cyclonedx requis)
sbom:
	cargo cyclonedx -q --format json --spec-version 1.5 --override-filename crypte.cdx
	mkdir -p dist
	cp app/src-tauri/crypte.cdx.json dist/Crypte.cdx.json
	rm -f crates/crypte-core/crypte.cdx.json app/src-tauri/crypte.cdx.json
