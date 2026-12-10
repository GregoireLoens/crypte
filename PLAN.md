# Crypte — Cadrage du projet

> Gestionnaire de mots de passe **open source, local-first et zero-knowledge**, avec une UX moderne.
> Nom : **Crypte** (décidé le 2026-12-08 ; « GPass » écarté — nom pollué dans la niche).

## 1. Vision

KeePass a prouvé la valeur du modèle « tes secrets, chiffrés, sous ton contrôle ». Sa faiblesse : l'UX.
Crypte : **garder le modèle local-first / zero-knowledge, et livrer une expérience 2026-grade** (recherche instantanée, générateur, TOTP, autofill, monitoring de fuites).

Références existantes et angle d'attaque :

| Projet | Force | Faiblesse pour nous |
|---|---|---|
| KeePassXC | Complet, local, open source | UX datée, pas d'autofill navigateur natif poussé |
| Bitwarden | Moderne, open source, autofill excellent | Architecture cloud-first (le self-hosted reste une infra à gérer) |
| Strongbox / apps kdbx mobiles | Interop KeePass | UX/mobile only, peu de surface desktop moderne |

**Le créneau Crypte : UX desktop moderne + 100 % local + open source, avec export sans lock-in.**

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
| UI | **Svelte** + Tailwind + Melt UI/Bits UI (accessibilité Radix) | Moderne, accessible, rapide à produire ; bundle léger, peu de boilerplate |
| Extension navigateur | TypeScript | APIs navigateur (autofill, fill events) |
| Mobile (plus tard) | Tauri 2 mobile, ou Flutter + FFI Rust | À caler selon l'appétit |

Crates Rust à évaluer : `argon2` (Argon2id), `aes-gcm` / `chacha20poly1305`, `zeroize`, `ring`, `totp-rs`, et une crate de parsing **kdbx** → ✅ résolu : crate `keepass` (voir §3, spike validé).

Alternatives envisagées :
- **Electron + TS** : le plus simple si profil JS, mais lourd ; crypto côté JS (libsodium-wrappers) avec risques liés au GC sur données sensibles.
- **Flutter** : joli pour desktop+mobile, mais crypto Dart faible → FFI Rust de toute façon.

→ **Confirmé : Tauri 2 + cœur Rust** (profil Rust ✓).

## 3. Format du coffre — DECIDÉ : `.kdbx` natif

**Décision (2026-12-08) : Option A — Crypte est un frontend moderne pour fichiers KDBX.**
- ✅ Interop immédiate : coffres existants, KeePassXC/KeePass 2, applis mobiles
- ✅ Pas de format à inventer, MVP rapide, zéro lock-in (le fichier EST le standard)
- ✅ Sync « gratuite » : l'utilisateur synchronise le `.kdbx` avec l'outil de son choix (Syncthing, Dropbox…) — cohérent avec le choix « local uniquement »
- ⚠️ On accepte les contraintes du schéma kdbx (qui supporte pourtant groupes, historique, pièces jointes, champs custom, icônes)

### Crates Rust candidates pour KDBX 3.1/4 (lecture + écriture) — SPIKE TERMINÉ ✅

**Verdict (2026-12-08) : cœur KDBX = crate `keepass` (sseemayer/keepass-rs, v0.18.7, MIT).**

| Crate | Verdict spike | Notes |
|---|---|---|
| `keepass` (sseemayer/keepass-rs) | ✅ **RETENU** — round-trip 14/14, MIT | v0.18.7, très active (164 versions, dernière release 2026-12-06, ~872 K téléchargements récents). Préserve les paramètres Argon2 (mémoire, itérations, parallélisme, version 19). Bonus roadmap : features `totp`, `challenge_response` (YubiKey), `serialization` (JSON) intégrées. |
| `keepassxcr` (tynes) | ❌ Écarté — round-trip 14/14 mais **GPL-3.0-or-later** | v0.3.1, projet de 7 semaines (oct. 2026), 136 téléchargements. La licence GPL contaminerait Crypte si l'on vise MIT/Apache-2.0 (§6). À revoisir uniquement si Crypte passe en GPLv3. |
| `keepass-ng` (ssrlive) | ❌ **DISQUALIFIÉ** — bug de corruption | Round-trip 14/14 en lecture, mais l'enregistrement corrompt les mots de passe de toutes les entrées (même non modifiées, historique compris). Reproduit avec un test no-op (`examples/ng-noop.rs`). |
| `kdbx-rs` (tonyfinn) | ❌ Non testé — **dormant (2024)** | Parsing + création — à éviter. |

**Méthode du spike** (`spike-kdbx/`, supprimé du repo le 2026-12-09 — code conservé dans l'historique git, commit `1891118`) : fixture KDBX 4 générée avec pykeepass (groupes imbriqués, champs custom protégés/non protégés, pièce jointe, historique 2 versions), modifications Rust (nouvelle entrée, changement mot de passe + note), re-vérification complète avec pykeepass.

**Contraintes à connaître avec `keepass`** :
- N'écrit que du **KDBX 4.1** → `db.upgrade()?` avant `save()`. Acceptable : 4.1 = dernière version (KeePass 2.40+, KeePassXC ≥ 2.7 lisent 4.1) et KDF plus solide. La lecture 3.1/4.0 reste possible pour l'import.
- `open`/`save` prennent le `DatabaseKey` **by value** → la clé maîtresse doit être réutilisable : `Credentials` (mot de passe `SecretString` + `KeyFile` zéroïsé) est conservé dans `Vault` et reconverti en `DatabaseKey` à chaque appel.
- Fichier clé : `DatabaseKey::with_keyfile(&mut dyn Read)` accepte n'importe quel fichier (XML v1/v2, binaire 32 octets, hex 64 octets, sinon SHA-256 du contenu) → Crypte mémorise les octets bruts, génère des `.key` 32 octets aléatoires et ne persiste que le *chemin* du fichier clé.
- Les mots de passe en clair ne doivent jamais transiter par des logs → hygiène `zeroize`/`secrecy` côté Crypte (déjà validé dans le spike).

### Crypto (déléguée à la crate, spec KDBX)
- KDF : **AES-KDF** ou **Argon2** (selon le fichier)
- Flux interne : AES-256-CBC ou ChaCha20 (KDBX 4) ; intégrité SHA-256/HMAC selon la version
- Ce que Crypte ajoute par-dessus : `zeroize` sur les tampons sensibles, jamais de logs de secrets, écriture atomique + checksum

## 4. Roadmap

> Choix acté : **sync intégrée hors périmètre** (local uniquement). Le `.kdbx` natif rend la sync manuelle triviale (Syncthing, Dropbox, git…).

### MVP — « utilisable seul au quotidien »
- [ ] Création d'un nouveau `.kdbx` / ouverture d'un `.kdbx` existant + déverrouillage (mot de passe maître, fichier clé, ou les deux)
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

## 6. Licence & gouvernance — DECIDÉ : Apache-2.0

- **Licence retenue (2026-12-08) : Apache-2.0** — adoption max + brevet explicite (clause de brevets, utile face aux géants).
- ✅ Compatible avec le cœur `keepass` (MIT) : du code MIT peut être lié dans un projet Apache-2.0.
- ⚠️ Si l'on basculait un jour vers `keepassxcr` (GPL-3.0-or-later), Crypte serait **forcé** en GPLv3 (Apache-2.0 est incompatible avec GPLv3).
- À ajouter au scaffold : fichier `LICENSE` (Apache-2.0), `NOTICE`, en-têtes de copyright, `SECURITY.md`.

## 7. Décisions & questions ouvertes

### Décidées (2026-12-08)
1. **Plateformes** : desktop d'abord (Windows/Linux/macOS) via Tauri 2 ; mobile + extension navigateur plus tard.
2. **Format** : `.kdbx` natif (option A, §3).
3. **Sync** : local uniquement, pas de sync intégrée (§4).
4. **Stack** : cœur Rust + Tauri 2 + UI web (§2).
5. **Cœur KDBX** : crate `keepass` v0.18.7 (MIT) — spike validé round-trip 14/14, écriture en KDBX 4.1 (§3). `keepass-ng` disqualifié (corruption), `keepassxcr` écarté (GPL + trop jeune).
6. **Licence** : **Apache-2.0** (§6) — compatible avec les dépendances MIT, clause de brevets.
7. **Nom** : **Crypte** — libre sur crates.io, aucun conflit trouvé dans la niche (« GPass » était pollué : gpass.io, extension Chrome, app iOS, format Revelation, gopass…).
8. **Framework UI** : **Svelte** + Tailwind + composants accessibles (Melt UI / Bits UI) — bundle léger, peu de boilerplate, écosystème Tauri de première classe.

> ✅ **Toutes les décisions de cadrage sont prises.** Prochaine étape : scaffold du repo (git init, workspace Cargo `crypte-core` + app Tauri 2 + frontend Svelte, LICENSE Apache-2.0).