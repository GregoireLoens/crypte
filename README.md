<p align="center">
  <img src="app/static/logo/crypte-horizontal.svg" alt="Crypte" width="260">
</p>

<p align="center">Gestionnaire de mots de passe <strong>open source, local-first et zero-knowledge</strong>, avec une UX moderne.</p>

- **Local-first** : ton coffre est un fichier `.kdbx` sur ta machine. Pas de compte, pas de serveur.
- **Zero-knowledge** : le mot de passe maître (et le fichier clé) ne quittent jamais l'appareil.
- **Déverrouillage flexible** : par mot de passe maître, par fichier clé, ou les deux (composition KeePass).
- **Interop KeePass** : format `.kdbx` natif (KeePass 2, KeePassXC).
- **Open source** : licence [Apache-2.0](LICENSE).

## Stack

| Couche | Technologie |
|---|---|
| Cœur (KDBX, crypto, CRUD) | Rust — crate [`keepass`](https://github.com/sseemayer/keepass-rs) |
| Desktop | [Tauri 2](https://v2.tauri.app) (Windows / Linux / macOS) |
| UI | Svelte 5 + design tokens CSS (6 schémas) |

## Structure

```
crypte/
├── PLAN.md            # cadrage, décisions, roadmap
├── Makefile           # build / dev / check en une commande
├── scripts/
│   ├── build-release.sh   # make build (AppImage + binaire dans dist/)
│   ├── install.sh         # installation / mise à jour en une ligne
│   └── test-install.sh    # tests sandbox d'install.sh (sans réseau)
├── crates/
│   └── crypte-core/   # cœur Rust : ouverture/écriture kdbx, CRUD, générateur
└── app/               # application Tauri 2 + frontend Svelte
```

## Installation (Linux x86-64)

```sh
curl -fsSL https://raw.githubusercontent.com/GregoireLoens/crypte/main/scripts/install.sh | bash
```

Installe la dernière release (AppImage vérifiée par somme SHA-256) :
commande `crypte` dans `~/.local/bin`, icône et entrée dans le menu des applications.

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

> La version est déclarée à trois endroits à garder synchronisés :
> `Cargo.toml` (workspace), `app/package.json` et `app/src-tauri/tauri.conf.json`.

## Développement

```sh
make dev        # app desktop en dev (Vite + Tauri)
make check      # fmt --check + clippy zéro warning + tests + svelte-check
make test       # tests Rust uniquement
cargo test -p crypte-core   # cœur Rust seul
```

## Licence

Apache-2.0 — voir [LICENSE](LICENSE).