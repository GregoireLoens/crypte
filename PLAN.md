# GPass — Cadrage du projet

> Gestionnaire de mots de passe **open source, local-first et zero-knowledge**, avec une UX moderne.
> Nom de travail : **GPass** (renommable).

## 1. Vision

KeePass a prouvé la valeur du modèle « tes secrets, chiffrés, sous ton contrôle ». Sa faiblesse : l'UX.
GPass : **garder le modèle local-first / zero-knowledge, et livrer une expérience 2026-grade** (recherche instantanée, générateur, TOTP, autofill, monitoring de fuites).

Références existantes et angle d'attaque :

| Projet | Force | Faiblesse pour nous |
|---|---|---|
| KeePassXC | Complet, local, open source | UX datée, pas d'autofill navigateur natif poussé |
| Bitwarden | Moderne, open source, autofill excellent | Architecture cloud-first (le self-hosted reste une infra à gérer) |
| Strongbox / apps kdbx mobiles | Interop KeePass | UX/mobile only, peu de surface desktop moderne |

**Le créneau GPass : UX desktop moderne + 100 % local + open source, avec export sans lock-in.**

### Principes non négociables
1. **Local-first** : le coffre est un fichier sur la machine. Pas de compte, pas de serveur obligatoire.
2. **Zero-knowledge** : le mot de passe maître ne quitte jamais l'appareil ; tout le chiffrement/déchiffrement est local. Un futur sync ne transporte que des blobs déjà chiffrés.
3. **Auditable** : code lisible, modèle de menace documenté, builds reproductibles, releases signées.
4. **Pas de lock-in** : export toujours possible (.kdbx, CSV/JSON).

### Non-objectifs (au début)
- Fonctions équipes/entreprises (coffres partagés admin, SSO, audit)
- Cloud propriétaire
- Télémétrie

## 2. Stack — DECIDÉ : Tauri 2 + cœur Rust

| Couche | Choix | Pourquoi |
|---|---|---|
| Cœur (crypto, format, sync) | **Rust** | Safety mémoire, `zeroize`, un seul code réutilisable desktop/mobile/CLI |
| Desktop | **Tauri 2** | Léger, natif, support mobile (iOS/Android) dans la v2 |
| UI | **Svelte ou React** + Tailwind + shadcn/ui (Radix) | Moderne, accessible, rapide à produire |
| Extension navigateur | TypeScript | APIs navigateur (autofill, fill events) |
| Mobile (plus tard) | Tauri 2 mobile, ou Flutter + FFI Rust | À caler selon l'appétit |

Crates Rust à évaluer : `argon2` (Argon2id), `aes-gcm` / `chacha20poly1305`, `zeroize`, `ring`, `totp-rs`, et une crate de parsing **kdbx** (à vérifier : lecture + écriture KDBX 4).

Alternatives envisagées :
- **Electron + TS** : le plus simple si profil JS, mais lourd ; crypto côté JS (libsodium-wrappers) avec risques liés au GC sur données sensibles.
- **Flutter** : joli pour desktop+mobile, mais crypto Dart faible → FFI Rust de toute façon.

→ **Confirmé : Tauri 2 + cœur Rust** (profil Rust ✓).

## 3. Format du coffre — DECIDÉ : `.kdbx` natif

**Décision (2026-12-08) : Option A — GPass est un frontend moderne pour fichiers KDBX.**
- ✅ Interop immédiate : coffres existants, KeePassXC/KeePass 2, applis mobiles
- ✅ Pas de format à inventer, MVP rapide, zéro lock-in (le fichier EST le standard)
- ✅ Sync « gratuite » : l'utilisateur synchronise le `.kdbx` avec l'outil de son choix (Syncthing, Dropbox…) — cohérent avec le choix « local uniquement »
- ⚠️ On accepte les contraintes du schéma kdbx (qui supporte pourtant groupes, historique, pièces jointes, champs custom, icônes)

### Crates Rust candidates pour KDBX 3.1/4 (lecture + écriture)

| Crate | État | Notes |
|---|---|---|
| `keepass` (sseemayer/keepass-rs) | v0.18.7, très active, la plus téléchargée (~1,3 M) | Standard de fait, lecture + écriture, AES-KDF/Argon2 |
| `keepass-ng` (ssrlive) | v0.12.0, active | Fork de `keepass` avec améliorations |
| `keepassxcr` (tynes) | v0.3.1, mise à jour 2026-10 | Réimplémentation de keepassxc-cli, lecture + écriture 3.1/4.x |
| `kdbx-rs` (tonyfinn) | v0.5.2, **dormant (2024)** | Parsing + création — à éviter |

**Spike obligatoire avant l'UI** : ouvrir un `.kdbx` réel créé avec KeePassXC et KeePass 2, lister, modifier, enregistrer, rouvrir dans KeePassXC → round-trip sans perte (métadonnées inconnues, icônes, pièces jointes, historique, champs protégés). C'est le risque technique n°1 du projet.

### Crypto (déléguée à la crate, spec KDBX)
- KDF : **AES-KDF** ou **Argon2** (selon le fichier)
- Flux interne : AES-256-CBC ou ChaCha20 (KDBX 4) ; intégrité SHA-256/HMAC selon la version
- Ce que GPass ajoute par-dessus : `zeroize` sur les tampons sensibles, jamais de logs de secrets, écriture atomique + checksum

## 4. Roadmap

> Choix acté : **sync intégrée hors périmètre** (local uniquement). Le `.kdbx` natif rend la sync manuelle triviale (Syncthing, Dropbox, git…).

### MVP — « utilisable seul au quotidien »
- [ ] Création d'un nouveau `.kdbx` / ouverture d'un `.kdbx` existant + déverrouillage (mot de passe maître)
- [ ] CRUD entrées (titre, login, mot de passe, URL, notes, champs custom) + dossiers
- [ ] Générateur de mots de passe (longueur, jeu de caractères, mode passphrase)
- [ ] Indicateur de force + estimation d'entropie
- [ ] Recherche globale instantanée
- [ ] Copie presse-papiers + effacement auto (délai configurable)
- [ ] Auto-lock (inactivité, verrou OS)
- [ ] Sauvegarde `.kdbx` (écriture atomique + backup de sécurité)
- [ ] Mode sombre

### v1.0 — « alternative crédible »
- [ ] Import/export CSV / JSON (interop avec les autres outils)
- [ ] Historique des entrées (anciens mots de passe)
- [ ] Pièces jointes
- [ ] **TOTP/HOTP** (RFC 6238 / 4226) avec compte à rebours
- [ ] Monitoring de fuites : HaveIBeenPwned en **k-anonymity** + détection mots de passe faibles/réutilisés
- [ ] Rapport d'audit (faibles, anciens, réutilisés)
- [ ] Tags, favoris
- [ ] Réglages (presse-papiers, auto-lock, thème)

### v1.5 — « vie quotidienne »
- [ ] **Extension navigateur** (autofill + génération inline) ← feature tueuse
- [ ] Biométrie (Windows Hello / Touch ID) pour déverrouiller
- [ ] CLI (`gpass generate`, etc.) — optionnel, surveiller le scope
- [ ] i18n (FR/EN)

### v2.0 — « power user » (toujours 100 % local)
- [ ] Autofill desktop (accessibilité OS : UI Automation / AT-SPI)
- [ ] Passkeys / WebAuthn (FIDO2) — ambitieux, à scoper séparément
- [ ] Déverrouillage du coffre par clé matériel FIDO2
- [ ] Types d'entrées dédiés (cartes bancaires, pièces d'identité, notes sécurisées)
- [ ] API plugins ?

### Idées plus loin
- Accès d'urgence (attention au zero-knowledge)
- Coffre cartes bancaires / pièces d'identité
- Déverrouillage du coffre par clé matériel FIDO2

## 5. Sécurité (transversal, dès le MVP)

- **Modèle de menace documenté** : attaquant local, malware, evil maid, serveur de sync compromis, force brute offline…
- Mémoire sensible : `zeroize`, pas de swap/logs de secrets, hygiène presse-papiers
- Écriture atomique + checksums (ne jamais corrompre le coffre)
- Zéro télémétrie, zéro analytics tiers
- Builds reproductibles + releases signées
- `SECURITY.md` + politique de divulgation
- Tests : vecteurs officiels (Argon2, AES-GCM, TOTP), tests de round-trip kdbx, tests E2E UI
- Audit externe : objectif v2 (au minimum une revue de sécurité publique)

## 6. Licence & gouvernance (à décider)

- **MIT / Apache-2.0** : adoption max
- **GPLv3 / AGPLv3** : interdit les forks propriétaires (choix de KeePassXC, Bitwarden…)
- Projet solo ou visée communautaire ? → impacte CONTRIBUTING, revue de code, roadmap

## 7. Décisions & questions ouvertes

### Décidées (2026-12-08)
1. **Plateformes** : desktop d'abord (Windows/Linux/macOS) via Tauri 2 ; mobile + extension navigateur plus tard.
2. **Format** : `.kdbx` natif (option A, §3).
3. **Sync** : local uniquement, pas de sync intégrée (§4).
4. **Stack** : cœur Rust + Tauri 2 + UI web (§2).

### À décider
5. **Licence** : MIT/Apache-2.0 vs GPLv3/AGPLv3 (§6)
6. **Framework UI** : Svelte vs React
7. **Nom définitif** : GPass ou autre ?