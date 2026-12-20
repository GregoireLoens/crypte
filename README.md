<p align="center">
  <img src="app/static/logo/crypte-horizontal.svg" alt="Crypte" width="260">
</p>

<p align="center">Gestionnaire de mots de passe <strong>local-first et zero-knowledge</strong>, avec une UX moderne.</p>

<p align="center">
  <a href="https://github.com/GregoireLoens/crypte/actions/workflows/security.yml"><img src="https://github.com/GregoireLoens/crypte/actions/workflows/security.yml/badge.svg?branch=main" alt="Contrôles de sécurité"></a>
</p>

- **Local-first** : ton coffre est un fichier `.kdbx` sur ta machine. Pas de compte, pas de serveur.
- **Zero-knowledge** : le mot de passe maître (et le fichier clé) ne quittent jamais l'appareil.
- **Déverrouillage flexible** : par mot de passe maître, par fichier clé, ou les deux (composition KeePass).
- **Complet** : entrées, dossiers, tags/favoris, champs personnalisés, historique, pièces jointes, TOTP, générateur, audit local (mots de passe faibles/réutilisés/anciens), import/export CSV-JSON.
- **Sûr** : changement de mot de passe/fichier clé (re-chiffrement atomique), **sauvegardes `.bak` faciles** (instantanés horodatés créés en un clic, listés/restaurés/supprimés dans l’app, en plus du `.bak` roulant automatique), verrouillage automatique, presse-papiers effacé automatiquement, permissions `0600`.
- **Interop KeePass** : format `.kdbx` natif (KeePass 2, KeePassXC), testé en interopérabilité.
- **Licence** : [MITNC-1.0](LICENSE), avec des exclusions et obligations spécifiques à lire avant réutilisation.

Guide d’utilisation détaillé : [docs/UTILISATION.md](docs/UTILISATION.md).
Architecture et contrats techniques : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

Interface et design system synchronisés avec le projet OpenDesign
« crypte design » pour les tokens Material 3, logos, polices et primitives
communes : `app/src/lib/design/tokens.css`, `app/src/app.css`,
`app/static/logo/`, `app/static/fonts/`. Les styles propres à chaque écran
restent scopés dans leurs composants Svelte.

## Stack

| Couche | Technologie |
|---|---|
| Cœur (KDBX, crypto, CRUD) | Rust — crate [`keepass`](https://github.com/sseemayer/keepass-rs) |
| Desktop | [Tauri 2](https://v2.tauri.app) — Linux en 1.0 (Windows/macOS prévus en 1.5) |
| UI | Svelte 5 + design tokens CSS (schémas calcaire clair / encre sombre) |

## Structure

```
crypte/
├── Makefile           # build / dev / check / sécurité en une commande
├── deny.toml          # politique cargo-deny (licences, sources, avis)
├── scripts/
│   ├── build-release.sh   # make build (AppImage + binaire dans dist/)
│   ├── install.sh         # installation / mise à jour en une ligne
│   ├── test-install.sh    # tests sandbox d'install.sh (sans réseau)
│   ├── security-check.sh  # audits Rust/npm + deny + tests + interop
│   ├── test-interop.sh    # make interop (échange KDBX avec KeePassXC)
│   ├── test-e2e.sh        # vrai binaire + KDBX temporaire isolé
│   ├── test-contracts.mjs # commandes Tauri et codes d'erreur Rust/TS
│   ├── version.mjs        # vérifie ou met à jour les versions synchronisées
│   └── fuzz.sh            # make fuzz (cargo-fuzz, 60 s par défaut)
├── fuzz/              # cibles cargo-fuzz (hors workspace)
├── docs/              # guide, architecture, ASVS, modèle de menace
├── crates/crypte-core/
│   ├── src/vault/     # modèle, CRUD, groupes, sauvegardes, persistence
│   ├── src/transfer/  # codecs et import/export CSV/JSON
│   ├── src/atomic.rs  # écritures atomiques 0600 et temporaires uniques
│   └── src/password.rs # évaluation partagée de la robustesse
├── app/
│   ├── src/           # frontend Svelte, sélecteurs et composants par domaine
│   ├── src-tauri/     # état, configuration, session et commandes par domaine
│   └── e2e/           # parcours natifs WebDriver isolés
└── .github/workflows/ # release.yml + security.yml
```

## Installation (Linux x86-64)

Prérequis : `curl` et `sha256sum` (paquet `coreutils`). Aucune compilation ni
droit root : le script télécharge la dernière AppImage depuis la release GitHub,
vérifie sa somme SHA-256 et l'installe dans `~/.local`.

```sh
curl -fsSL https://raw.githubusercontent.com/GregoireLoens/crypte/main/scripts/install.sh | bash
```

Installe la dernière release : commande `crypte` dans `~/.local/bin`, icône et
entrée dans le menu des applications.

- **Mettre à jour** : relancer exactement la même commande (no-op si déjà à jour) —
  ou son alias explicite `--update`.
- **Vérifier sans installer** : ajouter `--check` (affiche la version installée et la
  dernière disponible ; codes de retour : `0` = à jour, `2` = mise à jour disponible).
- **Version précise** : ajouter `--version 0.1.0` (via `bash -s -- --version 0.1.0` après le pipe).
  Revenir à une version plus ancienne que l'installée exige `--force` (anti-downgrade).
- **Désinstaller** : `curl -fsSL https://raw.githubusercontent.com/GregoireLoens/crypte/main/scripts/install.sh | bash -s -- --uninstall`
  (binaire, menu, icône et configuration supprimés ; tes coffres `.kdbx` ne sont jamais touchés).

Depuis un clone, l'équivalent sans réseau (et dans l'autre sens, pour mettre à jour
depuis les sources) :

```sh
./scripts/install.sh --from-build   # installe l'AppImage de dist/ (no-op si déjà à jour)
make install                        # idem, avec build préalable si dist/ est vide
make update                         # rebuild complet puis réinstallation
make uninstall                      # désinstallation
```

Le script d'installation est testé en sandbox (HOME temporaire, faux téléchargements,
aucun réseau) par `scripts/test-install.sh` — aussi lancé par `make check`.

Chaque release publie aussi un **SBOM CycloneDX**, un fichier `SHA256SUMS.txt`
signé par Sigstore/cosign (keyless) et une attestation de provenance GitHub.
Vérification (exemple pour `v1.1.1`) :

```sh
cosign verify-blob --bundle SHA256SUMS.txt.sigstore.json \
  --certificate-identity "https://github.com/GregoireLoens/crypte/.github/workflows/release.yml@refs/tags/v1.1.1" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
gh attestation verify Crypte_1.1.1_amd64.AppImage --repo GregoireLoens/crypte
```

## Build depuis les sources

Prérequis : Rust, Node, et les dépendances système Tauri pour ta plateforme
(https://v2.tauri.app/start/prerequisites/ — sous Linux : `webkit2gtk-4.1`, `gtk3`, etc.).

```sh
make build
```

Produit dans `dist/` :

- `Crypte_<version>_amd64.AppImage` — un seul fichier, double-clic ou `./dist/Crypte_*.AppImage`
- `crypte` — binaire nu, `./dist/crypte` (nécessite les libs système ci-dessus)

Hors Linux, `make build` produit le binaire natif (Tauri ne cross-compile pas
les installeurs : un build Windows/macOS se fait sur l'OS cible).

> La version est déclarée à quatre endroits à garder synchronisés :
> `Cargo.toml` (workspace), `app/package.json`, `app/package-lock.json`
> (racine + `packages[""]`) et `app/src-tauri/tauri.conf.json`.

## Développement

```sh
make dev        # app desktop en dev (Vite + Tauri)
make check      # fmt + clippy + tests Rust + tests UI + svelte-check + tests d'install
make test       # tests Rust uniquement (dont sécurité, fonctionnels, perf, UI Vitest à part)
make test-ui    # tests UI : Vitest + Testing Library + axe-core
make test-e2e   # tests natifs : tauri-driver + WebKitWebDriver requis
cargo test -p crypte-core   # cœur Rust seul
make security   # audits Rust/npm + cargo deny + tests sécurité + interop KeePassXC
make interop    # échange KDBX avec KeePassXC (keepassxc-cli requis)
make fuzz       # fuzzing KDBX (nightly + cargo-fuzz, FUZZ_SECONDS=60)
make sbom       # SBOM CycloneDX dans dist/ (cargo-cyclonedx requis)
```

## Sécurité

Politique de divulgation et périmètre : [SECURITY.md](SECURITY.md).

Il n'existe pas d'outil unique qui « certifie » un gestionnaire de mots de
passe : la conformité se vérifie avec des outils reconnus et un référentiel
(OWASP ASVS), puis par un audit externe. Les contrôles automatisés disponibles :

| Contrôle | Outil / référentiel | Commande |
|---|---|---|
| Vulnérabilités des dépendances | RustSec `cargo-audit` | `make security` |
| Politique supply chain (avis, licences, sources, yanked) | `cargo-deny` + `deny.toml` | `make security` |
| Confidentialité au repos, intégrité, permissions `0600`, non-fuite des secrets, en-têtes KDBX hostiles et KDF démesurés | tests Rust (`crates/crypte-core/tests/security.rs`) | `make check` |
| Comportements 1.0/1.1 (rekey, backups roulant et horodatés, champs custom, historique, pièces jointes, TOTP, import/export, audit, réglages, perf 5 000 entrées) | tests Rust (`tests/features.rs`, `tests/backups.rs`, `tests/performance.rs`) | `make check` |
| UI, états critiques et accessibilité automatisée (axe-core) | Vitest + Testing Library (`app/src/**/*.test.ts`) | `make test-ui` |
| Conformité au format KDBX | KeePassXC (`keepassxc-cli`, implémentation de référence) | `make interop` |
| Robustesse de l'ouverture de coffre (panics, entrées malformées) | `cargo-fuzz` (libFuzzer) | `make fuzz` |
| CSP Tauri stricte (sans `unsafe-inline`) | test de configuration | `make check` |
| Intégrité de la release | SBOM CycloneDX, sommes SHA-256 signées cosign (keyless), attestation de provenance GitHub | workflow `Release` |

Le workflow [`.github/workflows/security.yml`](.github/workflows/security.yml)
rejoue ces contrôles à chaque push/PR et chaque semaine. L'auto-évaluation
interne OWASP ASVS 5.0 et le modèle de menace sont documentés dans
[`docs/ASVS.md`](docs/ASVS.md) et [`docs/MODELE-MENACE.md`](docs/MODELE-MENACE.md) ;
un audit de sécurité externe indépendant reste recommandé.

## Licence

MITNC-1.0 — voir [LICENSE](LICENSE). Cette licence personnalisée comporte des
exclusions et des obligations de redistribution spécifiques.
