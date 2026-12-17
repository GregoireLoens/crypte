# Politique de sécurité

Crypte est un gestionnaire de mots de passe : la sécurité est le cœur du
produit. Merci de signaler toute vulnérabilité de façon **responsable**.

## Signaler une vulnérabilité

- **Ne pas** ouvrir d'issue publique pour une faille exploitable.
- Utiliser l'onglet **Security → Report a vulnerability** du dépôt GitHub
  (avis de sécurité privé), ou contacter le mainteneur en privé.
- Inclure : version concernée, description, étapes de reproduction, impact
  estimé, et éventuellement une preuve de concept.

## Engagement

- Accusé de réception sous **72 h**.
- Évaluation et plan de correction sous **7 jours**.
- Divulgation coordonnée : la faille est publiée après correction et release,
  avec crédit au rapporteur (sauf demande d'anonymat).

## Périmètre

Sont concernés : le cœur Rust (`crates/crypte-core`), le backend Tauri
(`app/src-tauri`), le frontend Svelte (`app/src`), les scripts d'installation et
les releases. Sont hors périmètre : la sécurité physique de la machine, les
coffres `.kdbx` eux-mêmes (format KeePass standard) et les dépendances tierces
(à signaler à leurs mainteneurs, nous relaierons les mises à jour).

## Vérifications automatisées

Le dépôt embarque une suite de contrôles, rejouée par `make security`,
`make check` et le workflow GitHub `Security` :

- **`cargo-audit`** (base RustSec) : vulnérabilités connues, crates yanked et
  avis « unmaintained » (configuration : `.cargo/audit.toml`).
- **`cargo-deny`** (`deny.toml`) : liste blanche de licences, registres
  autorisés, interdiction des wildcards, avis RustSec.
- **Tests de sécurité** (`crates/crypte-core/tests/security.rs`) : aucun secret
  en clair dans le `.kdbx`, détection d'altération du chiffré/en-tête, backup
  `.bak` récupérable, permissions propriétaire `0600` (coffre, backup, fichiers
  clés, exports, réglages), erreurs et `Debug` sans fuite de secrets, rejet
  sans panique de fichiers KDBX malformés/mutés, refus des paramètres KDF
  démesurés.
- **Tests fonctionnels** (`crates/crypte-core/tests/features.rs`) : champs
  personnalisés, tags, favoris, historique/restauration, pièces jointes, TOTP,
  rekey, restauration `.bak`, import/export JSON/CSV, audit local et réglages.
- **Validation défensive de l'en-tête** (`crates/crypte-core/src/kdbx_guard.rs`) :
  accès bornés, `VariantDictionary` vérifiés et limites KDF (mémoire, itérations,
  parallélisme, tours AES) appliquées avant de confier le fichier à la crate
  `keepass`, qui panique sinon sur certaines entrées hostiles.
- **Interopérabilité KDBX** (`crates/crypte-core/tests/interop.rs`,
  `make interop`) : création, lecture et édition croisées avec `keepassxc-cli`
  (KDBX 4.1, Argon2, AES-KDF, fichier clé seul, mot de passe + fichier clé,
  champs personnalisés, TOTP, pièces jointes, rekey ; les coffres KDBX 3.x sont
  réécrits en KDBX 4.1 à la sauvegarde).
- **Fuzzing** (`fuzz/`, `make fuzz`) : cible `fuzz_kdbx_open` (cargo-fuzz /
  libFuzzer) sur le chemin d'ouverture réel (`Vault::open`) et le fichier clé.
- **CSP Tauri** : test de `app/src-tauri/tauri.conf.json` (aucun
  `unsafe-inline`/`unsafe-eval`, aucun wildcard, pas de ressource distante).
- **CI** (`.github/workflows/security.yml`) : push/PR et exécution
  hebdomadaire pour détecter les nouveaux avis RustSec.

Référentiel de vérification : **OWASP ASVS** (Application Security Verification
Standard). Ces contrôles automatisés ne remplacent pas un audit de sécurité
externe, seul niveau permettant une certification formelle (objectif v2).

Prérequis locaux : `cargo install --locked cargo-audit cargo-deny`,
`keepassxc-cli` pour l'interopérabilité, et `rustup toolchain install nightly`
+ `cargo install --locked cargo-fuzz` pour le fuzzing.

## Bonnes pratiques du projet

- Aucun secret (mot de passe maître, fichier clé, contenu du coffre) n'est
  journalisé ni transmis.
- Chiffrement et déchiffrement 100 % locaux, via la crate `keepass`.
- En-tête KDBX validé de façon défensive avant le parseur (entrées malformées
  et KDF démesurés rejetés proprement).
- Écriture atomique des coffres (fichier temporaire + renommage), backup
  atomique `.bak` de la version précédente et permissions propriétaire `0600`
  (coffre, backup, fichiers clés générés, exports explicites, réglages).
- Aucune requête réseau dans cette version (la vérification de fuites HIBP
  opt-in est différée à une version ultérieure) ; les exports en clair sont
  toujours une action explicite de l'utilisateur.
- CSP stricte dans l'application (scripts inline hashés par Tauri, aucun
  `'unsafe-inline'`).
- Zéro télémétrie, zéro analytics tiers.
- Builds de release construits par CI et vérifiables par somme SHA-256.
