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
├── crates/
│   └── crypte-core/   # cœur Rust : ouverture/écriture kdbx, CRUD, générateur
├── app/               # application Tauri 2 + frontend Svelte
└── spike-kdbx/        # spike de validation KDBX (référence, non livré)
```

## Développement

```sh
# Cœur Rust
cargo test -p crypte-core

# App desktop (nécessite les dépendances Tauri : https://v2.tauri.app/start/prerequisites/)
cd app && npm install && npm run tauri dev
```

## Licence

Apache-2.0 — voir [LICENSE](LICENSE).