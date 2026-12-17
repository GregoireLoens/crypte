# Auto-évaluation OWASP ASVS 5.0 — Crypte 1.1

> **Portée et limite** : ce document est une **auto-évaluation interne** de
> Crypte (application desktop locale Tauri 2 + extension Chrome/Firefox, cible
> Linux en 1.1), réalisée le 2026-12-17 sur la base du référentiel **OWASP ASVS
> 5.0.0** (17 chapitres, 345 exigences). Ce n'est **pas un audit indépendant** :
> un audit de sécurité externe reste recommandé et est planifié après la 1.0 (hors 1.1).
> Les chapitres sans objet pour une application locale sans serveur sont marqués
> **N/A** avec justification.

## Synthèse

- **Niveau visé** : ASVS **L1 + L2** pour les exigences applicables à une
  application desktop locale, sans serveur web ni API réseau.
- **Périmètre technique** : `crates/crypte-core` (Rust), `crates/crypte-bridge`
  (pont local, appairage, hôte natif), `app/src-tauri` (backend Tauri, socket
  IPC locale), `app/src` (Svelte 5), `extension/` (Chrome/Firefox MV3),
  `scripts/`, workflows CI, binaires et release GitHub (Linux AppImage + zips
  d’extension, v1.1).
- **Hors périmètre 1.1** : builds Windows/macOS (prévus v1.5), monitoring HIBP
  opt-in (différé 1.2, non activé, zéro requête réseau), publication sur les
  stores Chrome/AMO (zips locaux), TOTP dans l’extension, audit externe
  indépendant.
- **Preuves** : tests `cargo test --workspace` (dont `tests/security.rs`,
  `tests/backups.rs`, `tests/features.rs`, `tests/performance.rs`,
  `tests/interop.rs` avec KeePassXC, tests `crypte-bridge` et `browser_ipc`),
  tests UI `npm test` (Vitest + Testing Library + axe-core), tests extension
  `node --test extension/tests/*.test.mjs`, `scripts/test-install.sh`, fuzzing
  `cargo-fuzz`, `cargo audit` + `cargo deny`, workflow GitHub `Security`
  hebdomadaire.

## Évaluation par chapitre ASVS 5.0

Légende : ✅ conforme au périmètre / 🟡 partiel ou mesure compensatoire /
➖ N/A (sans objet).

| Chapitre | Statut | Constat et preuves |
|---|---|---|
| **V1 — Encoding and Sanitization** | ✅ | Svelte échappe le contenu par défaut et aucun `{@html}` n'est utilisé ; CSP interdit les scripts inline et les ressources externes ; les entrées KDBX/CSV/JSON sont validées ou parsées par des bibliothèques sûres (serde, csv, keepass) ; les noms de pièces jointes interdisent séparateurs de chemin et `..`. |
| **V2 — Validation and Business Logic** | ✅ | Validation Rust des drafts (titre, champs personnalisés réservés/doublons, URI TOTP et bornes période/chiffres), limites de taille des pièces jointes (25 Mio), bornes KDF anti-DoS, détection de doublons à l'import, garde des modifications non enregistrées au verrouillage/fermeture, tests métier. |
| **V3 — Web Frontend Security** | ✅ / ➖ | Application locale sans cookies, sans session web, sans origine distante. CSP Tauri stricte testée (`csp_is_strict_and_forbids_inline_scripts`), `connect-src ipc:` uniquement, `object-src 'none'`, `frame-ancestors 'none'`, pas d'`unsafe-inline`. Exigences cookies/CSRF/CORS : N/A (pas de serveur web). |
| **V4 — API and Web Service** | ➖ | Aucun serveur HTTP/API web. Seule surface : commandes Tauri IPC typées et validées ; CSP et permissions minimales. |
| **V5 — File Handling** | ✅ | Import/export et pièces jointes : taille maximale, noms filtrés, écriture atomique avec permissions `0600`, pas d’exécution de contenu importé ; sauvegardes `.bak` horodatées validées strictement (basename, motif, fichiers réguliers, pas de lien suivi), restaurations revalidées avant remplacement ; lecture des `.kdbx` avec validation d’en-tête défensive (`kdbx_guard.rs`) et garde-fous de ressources ; tests de permissions et fichiers malformés. |
| **V6 — Authentication** | ✅ / 🟡 | Mot de passe maître et/ou fichier clé (composition KeePass), KDF Argon2/AES-KDF renforcés, rejet des KDF faibles/démesurés, re-chiffrement atomique au changement de facteur (`rekey`), zéroïsation (`secrecy`/`zeroize`), aucun secret journalisé. 🟡 Pas de politique/force du mot de passe maître à la création ni de limitation de tentatives locale (défense principalement portée par le KDF et la physicalité de la machine). |
| **V7 — Session Management** | 🟡 | Verrouillage manuel et automatique sur inactivité (sauvegarde préalable), garde des modifications non enregistrées, effacement du presse-papiers au verrouillage, drop du coffre et zéroïsation. 🟡 Verrouillage sur événement veille/verrouillage OS non implémenté en 1.1 (timer d'inactivité seulement). Pas de session serveur (N/A). |
| **V8 — Authorization** | ✅ / ➖ | Application mono-utilisateur locale : autorisation portée par les permissions du système de fichiers (`0600` sur les fichiers sensibles) et le déverrouillage du coffre. **Extension navigateur** : appairage explicite confirmé dans l’UI (coffre déverrouillé requis), jeton propre à l’extension vérifié en temps constant pour chaque opération, révocation à chaud, portée limitée au site actif (origine normalisée), aucune énumération libre du coffre. Pas de rôles/multi-tenant (N/A). |
| **V9 — Self-contained Tokens** | ✅ / ➖ | Aucun jeton web/JWT. Le jeton d’appairage de l’extension est un secret aléatoire de 256 bits (CSPRNG), stocké côté application uniquement sous forme d’empreinte SHA-256 (`browser-pairings.json`, `0600`), comparé en temps constant, révocable et sans expiration implicite (révocation manuelle ou désinstallation). |
| **V10 — OAuth and OIDC** | ➖ | Aucun OAuth/OIDC. |
| **V11 — Cryptography** | ✅ / 🟡 | Aucune cryptographie maison : KDBX, AES/ChaCha20, HMAC, SHA, Argon2 et TOTP délégués à la crate `keepass` et ses dépendances auditées ; vecteurs et interopérabilité KeePassXC ; `cargo audit`/`cargo deny` ; fuzzing de l'ouverture ; RNG `OsRng` pour fichiers clés. 🟡 Dépendance cryptographique tierce (`keepass`) à maintenir ; `chrono` non maintenu (RUSTSEC-2026-0543, sans vulnérabilité connue) documenté dans `deny.toml`. |
| **V12 — Secure Communication** | ✅ / ➖ | Aucune communication réseau dans Crypte 1.1 (HIBP différé 1.2) ; l’extension n’émet aucune requête réseau et communique uniquement par messagerie native + socket Unix locale (`$XDG_RUNTIME_DIR/crypte/ipc.sock`, dossier `0700`, socket `0600`), cadres JSON bornés (256 Kio) et timeouts. Manifestes natifs limités à l’ID d’extension Chrome fixe / add-on Firefox. Releases téléchargées via HTTPS GitHub avec vérification SHA-256 par `install.sh` ; signatures Sigstore/cosign et SBOM CycloneDX ajoutées à la release (voir `SECURITY.md`). |
| **V13 — Configuration** | ✅ | CSP stricte de l’app et de l’extension (`script-src 'self'`, aucun `eval`/`unsafe-inline`/ressource distante), capacités Tauri minimales (`core:default`, `core:event:allow-listen/unlisten`, `core:window:allow-destroy`, plugins dialogues/presse-papiers strictement nécessaires), permissions d’extension minimales (`nativeMessaging`, `storage`, `activeTab`, content scripts http/https), aucun `externally_connectable`, pas de debug en release, fichiers de configuration non secrets et appairages en `0600`, `deny.toml` (licences/sources/wildcards), `Cargo.lock` versionné, builds CI reproductibles par tag. |
| **V14 — Data Protection** | ✅ / 🟡 | Coffre chiffré au repos (KDBX), `.bak` roulante et instantanés `.bak` horodatés atomiques `0600`, exports explicites en clair avec confirmation et `0600`, presse-papiers effacé automatiquement (délai configurable), aucune télémétrie, erreurs et `Debug` sans fuite de secrets (testé). Extension : identifiants en attente uniquement en mémoire du service worker (jamais sur disque), jeton d’appairage seul dans `storage.local`, aucun secret journalisé. 🟡 Permissions `0600` effectives sur Unix/Linux ; Windows/macOS hors 1.1 (v1.5). Le swap/veille de la machine et un profil navigateur compromis ne sont pas contrôlés par l’application. |
| **V15 — Secure Coding and Architecture** | ✅ / 🟡 | Rust memory-safe, `cargo fmt --check`, `clippy -D warnings`, `cargo-audit`/`cargo-deny`, validation défensive d'en-têtes KDBX, fuzzing ~600k+ exécutions, tests d'intégration et interop, tests d'appairage/auth/origine du pont, tests Node de l'extension, revue des messages d'erreur. 🟡 Audit externe indépendant non encore réalisé (auto-évaluation seulement) ; dépendances npm de développement SvelteKit signalées par `npm audit` (aucune vulnérabilité en dépendances de production `--omit=dev`). |
| **V16 — Security Logging and Error Handling** | ✅ / 🟡 | Aucun secret dans les logs/messages d'erreur (testé), aucune télémétrie, erreurs typées `thiserror` côté Rust et messages actionnables côté UI, échecs d'écriture atomique sans corruption du coffre. 🟡 Pas de journal d'événements de sécurité persistant (application locale sans backend ; choix volontaire de minimisation). |
| **V17 — WebRTC** | ➖ | Aucune fonctionnalité WebRTC. |

## Écarts connus et plan de traitement

1. **Audit de sécurité indépendant** : à planifier (pentest ciblé desktop/KDBX/
   Tauri et revue cryptographique) ; ce document sert de base de périmètre.
2. **Verrouillage sur veille/verrouillage OS** (V7) : à ajouter (événements
   Tauri/OS) — non bloquant pour 1.1, suivi dans `PLAN.md`.
3. **Force du mot de passe maître** (V6) : indicateur de force et
   avertissement à la création souhaitables en 1.x.
4. **Monitoring de fuites HIBP** : non activé en 1.1 (zéro réseau) ;
   implémentation opt-in différée en 1.2.
7. **Extension navigateur** : zips locaux non publiés sur Chrome Web Store /
   AMO en 1.1 ; TOTP navigateur, remplissage automatique sans geste utilisateur
   et passkeys hors périmètre.
5. **Builds Windows/macOS** (V14/V13) : prévus en 1.5 (signature/notarization
   et permissions spécifiques incluses).
6. **Dépendances npm de développement** : `npm audit --omit=dev` est propre ;
   les avis `npm audit` portent sur la chaîne de build SvelteKit de
   développement, à mettre à jour lors d'une montée de version majeure dédiée.

## Vérification

```sh
make check        # fmt, clippy, tests Rust + tests UI + svelte-check + install
make security     # cargo audit, cargo deny, tests sécurité, interop KeePassXC
make interop      # échange KDBX avec keepassxc-cli
make fuzz         # fuzzing cargo-fuzz (FUZZ_SECONDS=60)
npm --prefix app test   # tests UI + accessibilité axe-core
make test-extension     # compilation TypeScript + tests Node de l'extension
./scripts/test-install.sh   # installation/désinstallation du pont natif en sandbox
```
