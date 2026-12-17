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

Sont concernés : le cœur Rust (`crates/crypte-core`), le pont navigateur
(`crates/crypte-bridge`, socket locale, appairage, hôte de messagerie natif),
le backend Tauri (`app/src-tauri`), le frontend Svelte (`app/src`), l'extension
Chrome/Firefox (`extension/`), les scripts d'installation et les releases. Sont
hors périmètre : la sécurité physique de la machine, les coffres `.kdbx`
eux-mêmes (format KeePass standard) et les dépendances tierces (à signaler à
leurs mainteneurs, nous relaierons les mises à jour).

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
- **Tests fonctionnels** (`crates/crypte-core/tests/features.rs`,
  `tests/backups.rs`) : champs personnalisés, tags, favoris,
  historique/restauration, pièces jointes, TOTP, rekey (suppression ou
  conservation choisie des instantanés), sauvegardes `.bak` horodatées
  (création/liste/restauration/suppression, validations de noms, permissions),
  import/export JSON/CSV, audit local et réglages.
- **Pont navigateur** (`crates/crypte-bridge`, tests de
  `app/src-tauri/src/browser_ipc.rs`, `extension/tests/`, `make test-extension`) :
  validation d'origines http(s), correspondance d'hôtes/sous-domaines,
  appairage par jeton aléatoire haché et compare en temps constant, auth
  obligatoire pour chaque opération, révocation, coffre verrouillé bloquant,
  portée au site actif, enregistrement, cadres bornés et CSP/manifestes de
  l'extension ; le cycle installation/désinstallation des manifestes natifs
  Chrome/Chromium/Firefox est testé par `scripts/test-install.sh`.
- **Tests de performance** (`crates/crypte-core/tests/performance.rs`) :
  coffre de 5 000 entrées / 100+ dossiers (création, sauvegarde, réouverture,
  recherche) avec seuils anti-régression.
- **Tests UI et accessibilité** (`app/src/**/*.test.ts`, `make test-ui`) :
  Vitest + Testing Library (éditeur, détail, liste, réglages, page
  principale, presse-papiers, verrouillage) et audit axe-core automatisé.
- **Référentiels** : auto-évaluation OWASP ASVS 5.0
  (`docs/ASVS.md`) et modèle de menace / périmètre d'audit
  (`docs/MODELE-MENACE.md`).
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

Référentiel de vérification : **OWASP ASVS 5.0** (auto-évaluation interne :
`docs/ASVS.md`). Ces contrôles automatisés et cette revue documentée ne
remplacent pas un audit de sécurité externe indépendant, recommandé avant
déploiement à grande échelle.

Prérequis locaux : `cargo install --locked cargo-audit cargo-deny`,
`keepassxc-cli` pour l'interopérabilité, `npm ci --prefix app` pour les tests
UI, et `rustup toolchain install nightly` + `cargo install --locked cargo-fuzz`
pour le fuzzing. `cargo install --locked cargo-cyclonedx` pour `make sbom`.

## Intégrité des releases

Chaque release GitHub publie l'AppImage, son icône, les zips de l'extension
Chrome/Firefox (`Crypte_<version>_chrome.zip`, `Crypte_<version>_firefox.zip`),
le SBOM CycloneDX (`Crypte_<version>.cdx.json`), `SHA256SUMS.txt` et sa signature Sigstore
(`SHA256SUMS.txt.sigstore.json`, cosign keyless via l'identité OIDC du workflow
`release.yml`), ainsi qu'une attestation de provenance GitHub pour l'AppImage.
Le script `install.sh` vérifie déjà la somme SHA-256 avant installation ; pour
une vérification renforcée de l'origine :

```sh
cosign verify-blob --bundle SHA256SUMS.txt.sigstore.json \
  --certificate-identity "https://github.com/GregoireLoens/crypte/.github/workflows/release.yml@refs/tags/v<X.Y.Z>" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
gh attestation verify Crypte_<X.Y.Z>_amd64.AppImage --repo GregoireLoens/crypte
```

## Bonnes pratiques du projet

- Aucun secret (mot de passe maître, fichier clé, contenu du coffre) n'est
  journalisé ni transmis.
- Chiffrement et déchiffrement 100 % locaux, via la crate `keepass`.
- En-tête KDBX validé de façon défensive avant le parseur (entrées malformées
  et KDF démesurés rejetés proprement).
- Écriture atomique des coffres (fichier temporaire + renommage), backup
  atomique `.bak` roulant et instantanés `.bak` horodatés, permissions
  propriétaire `0600` (coffre, backups, fichiers clés générés, exports
  explicites, réglages, appairages) ; restauration précédée d'un instantané de
  sécurité et revalidée avec les facteurs actuels.
- Aucune requête réseau dans cette version (la vérification de fuites HIBP
  opt-in est différée à la 1.2) ; les exports en clair sont toujours une action
  explicite de l'utilisateur. L'extension navigateur ne fait aucune requête
  réseau : elle parle uniquement à l'application déverrouillée via l'hôte
  natif et une socket Unix locale (`0600`), après appairage explicite avec
  confirmation dans Crypte. Le mot de passe maître n'est jamais saisi dans le
  navigateur ; le jeton d'appairage est stocké haché côté application et
  révocable dans Réglages.
- CSP stricte dans l'application (scripts inline hashés par Tauri, aucun
  `'unsafe-inline'`).
- Zéro télémétrie, zéro analytics tiers.
- Builds de release construits par CI, vérifiables par somme SHA-256, signés
  (cosign keyless), accompagnés d'un SBOM CycloneDX et d'une attestation de
  provenance GitHub.
