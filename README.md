# Crypte

Gestionnaire de mots de passe **open source, local-first et zero-knowledge**, avec une UX moderne.

- **Local-first** : ton coffre est un fichier `.kdbx` sur ta machine. Pas de compte, pas de serveur.
- **Zero-knowledge** : le mot de passe maître ne quitte jamais l'appareil.
- **Interop KeePass** : format `.kdbx` natif (KeePass 2, KeePassXC).
- **Open source** : licence [Apache-2.0](LICENSE).

## Stack

| Couche | Technologie |
|---|---|
| Cœur (KDBX, crypto, CRUD) | Rust — crate [`keepass`](https://github.com/sseemayer/keepass-rs) |
| Desktop | [Tauri 2](https://v2.tauri.app) (Windows / Linux / macOS) |
| UI | Svelte + Tailwind |

## Structure

```
crypte/
├── PLAN.md            # cadrage, décisions, roadmap
├── Makefile           # build / dev / check en une commande
├── scripts/
│   └── build-release.sh
├── crates/
│   └── crypte-core/   # cœur Rust : ouverture/écriture kdbx, CRUD, générateur
└── app/               # application Tauri 2 + frontend Svelte
```

## Build — exécutable lançable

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