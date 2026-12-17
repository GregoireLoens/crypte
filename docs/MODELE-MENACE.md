# Modèle de menace et périmètre d’audit — Crypte

> Document de référence pour une revue de sécurité interne ou externe. Il
> décrit les actifs, les acteurs, les menaces considérées et les mesures en
> place dans Crypte 1.1 (Linux-first, extension Chrome/Firefox incluse).
> Dernière mise à jour : 2026-12-17.

## 1. Actifs protégés

- Le **coffre `.kdbx`** et son contenu (identifiants, mots de passe, notes,
  champs personnalisés, pièces jointes, codes TOTP, historique).
- Le **mot de passe maître** et le **fichier clé**.
- Les **exports en clair** (JSON/CSV) et les **sauvegardes `.bak`** (roulante
  et instantanés horodatés, copies chiffrées).
- Le **presse-papiers** système (copie de secrets).
- Les **fichiers de configuration** (`settings.json`, `last-vault.txt`,
  `keyfiles.json`) qui ne contiennent pas de secrets mais des chemins, et
  `browser-pairings.json` (identifiants d’extension + empreintes SHA-256 des
  jetons d’appairage, jamais les jetons bruts).
- Les **identifiants remplis dans le navigateur** et les connexions en attente
  d’enregistrement (mémoire du service worker de l’extension, jamais sur
  disque), ainsi que le **jeton d’appairage** (storage.local de l’extension).

## 2. Acteurs et hypothèses

- **Utilisateur légitime** : possède la machine et les facteurs de
  déverrouillage.
- **Attaquant local** : accès au système de fichiers sans les facteurs (vol de
  disque, backup, autre compte utilisateur), malware local, lecture de logs ou
  du presse-papiers.
- **Attaquant réseau** : Crypte 1.1 n'émet **aucune requête réseau** ; pas de
  serveur, pas de compte, pas de télémétrie. Le seul canal réseau est le
  téléchargement de la release via HTTPS GitHub lors de l'installation/mise à
  jour, vérifié par SHA-256 (et signatures cosign de la release).
- **Fichier KDBX hostile** : coffre forgé/malformé visant un crash, une
  consommation mémoire/CPU excessive ou une corruption à l'ouverture/import.
  Un attaquant ayant déjà les facteurs est hors du modèle zero-knowledge.
- **Page web hostile / XSS** : tente de lire ou d’injecter des identifiants via
  le contenu de la page ou le DOM ; le content script s’exécute dans le monde
  isolé de l’extension, les éléments flottants sont dans un shadow DOM fermé
  et construits par API DOM (`textContent`, jamais `innerHTML`).
- **Autre processus local / extension non autorisée** : tente de se connecter
  à la socket locale ou de lancer l’hôte natif. Le socket est `0600` dans un
  dossier `0700`, l’hôte natif n’est déclaré qu’aux extensions allowlistées
  (ID Chrome fixe / add-on Firefox), et toutes les opérations sur le coffre
  exigent un jeton d’appairage de 32 octets aléatoires vérifié en temps
  constant ; la révocation est immédiate.

## 3. Menaces et mesures

| Menace | Mesures en place | Preuves / limites |
|---|---|---|
| Vol du `.kdbx` ou d'un backup | Chiffrement KDBX 4.1, KDF Argon2/AES-KDF renforcés, permissions `0600`, backup atomique | `tests/security.rs`, `tests/features.rs` ; KDF démesurés rejetés |
| Devinette hors-ligne du mot de passe maître | KDF renforcé (3 × 64 Mio Argon2 par défaut, AES ≥ 600k tours), facteur fichier clé possible | Interop KeePassXC ; pas de limite de tentatives locale (hors périmètre OS) |
| Fuite de secret dans logs/erreurs/Debug | `SecretString`/`SecretBox`/`Zeroizing`, messages d'erreur sans secret | `errors_and_debug_output_never_leak_secrets` |
| Fuite de secret dans le presse-papiers | Effacement automatique configurable (5–120 s), effacement au verrouillage | `clipboard.test.ts`, `tests/features.rs` |
| KDBX malformé / hostile | Validation défensive d'en-tête (bornes, VariantDictionary, limites KDF) avant la crate `keepass`, rejet sans panique | `kdbx_guard.rs`, `malformed_*`, fuzzing `fuzz_kdbx_open` |
| Écrasement/corruption du coffre | Écriture atomique (temp + rename), `fsync`, `.bak` roulant, instantanés horodatés `0600`, restauration validée (en-tête + parse avec les facteurs actuels) précédée d’un instantané de sécurité | `save_failure_does_not_corrupt_existing_vault`, `restore_backup_*`, `tests/backups.rs` |
| Ancien facteur encore valide après changement | `rekey` réécrit atomiquement et supprime le `.bak` roulant ; pour les instantanés horodatés, l’UI demande explicitement de les supprimer (recommandé) ou de les conserver en avertissant qu’ils restent ouvrables avec l’ancien facteur | `rekey_switches_credentials_and_drops_old_backup`, `rekey_can_delete_all_timestamped_backups`, interop |
| Nom de sauvegarde hostile / traversée de chemin | Validation stricte `<coffre>.kdbx.AAAA-MM-JJ-HHMMSS[-N].bak` (basename seul, fichiers réguliers uniquement, pas de lien suivi), noms testés | `tests/backups.rs` |
| Accès d’une extension/processus non appairé au pont local | Socket Unix `$XDG_RUNTIME_DIR/crypte/ipc.sock` (`0600`, dossier `0700`), manifestes de messagerie native limités à l’ID d’extension Chrome fixe / add-on Firefox, jeton 256 bits aléatoire haché SHA-256 dans `browser-pairings.json` (`0600`), comparaison en temps constant, révocation immédiate, `pair/start` conditionné à un coffre déverrouillé + confirmation UI | `crypte-bridge` (`pairing.rs`, `origin.rs`), tests `browser_ipc.rs` : auth requise pour chaque opération, jeton révoqué refusé, coffre verrouillé bloquant |
| Fuite d’identifiants vers un autre site / énumération | Origine normalisée http(s) uniquement (pas de chemin/identifiants/fichier), correspondance hôte exacte / `www.` / sous-domaine de domaine (jamais TLD seul/IP), liste limitée à 50 métadonnées sans mot de passe, mot de passe renvoyé seulement après clic et revérification Rust de l’origine + entrée, génération/enregistrement limités au site actif | `origin.rs`, `browser_ipc.rs` : `matching_and_credentials_are_scoped_to_active_origin`, `locked_vault_blocks_reads_writes_and_generation`, tests Node `url.test.mjs` |
| Injection de contenu / XSS via l’extension ou la page | Extension Manifest V3 CSP `script-src 'self'` sans `eval` ni ressource distante ; aucun `externally_connectable` ; content script isolé ; shadow DOM fermé créé par API DOM (`textContent`) ; hôte natif sans parsing de secrets au-delà du relais, cadres bornés 256 Kio | `extension/tests/manifest.test.mjs`, revue de code ; matrice manuelle Chrome/Firefox |
| Fuite de secrets de l’extension sur disque/réseau | Aucune requête réseau dans l’extension ; connexions en attente uniquement en mémoire du service worker (jamais `storage.local`) ; jeton d’appairage seul conservé dans `storage.local` (pas un secret de coffre) ; aucun log de secret | Revue de code, tests de protocole ; limite : compromission du profil navigateur = hors périmètre |
| Échec d’écriture/erreur du pont native | Cadres JSON bornés (256 Kio), erreurs typées sans secret, timeouts de socket 180 s, hôte natif sans crypto ni stockage, orienté uniquement par `CRYPTE_APPIMAGE` fourni par le lanceur installé, validation de toutes les entrées côté Rust | Tests `crypte-bridge` (cadres, protocole), `browser_ipc.rs` |
| Permissions trop larges | Fichiers créés en `0600` sur Unix (coffre, backups, clés, exports, réglages, config) | Tests Unix dédiés |
| Injection XSS / contenu actif dans l'UI | Svelte échappe par défaut, aucun `{@html}`, CSP stricte sans `unsafe-inline`, ressources locales uniquement | Test CSP, `a11y.test.ts` |
| Import/export malveillant ou involontaire | Confirmation explicite « secrets en clair », écriture `0600` atomique, validation des lignes, doublons ignorés | `features.rs`, `transfer.rs` |
| Dépendances vulnérables | `cargo-audit` (RustSec), `cargo-deny` (licences/sources/yanked), `Cargo.lock`, workflow `Security` hebdomadaire | `make security` |
| Chaîne d'approvisionnement de la release | Build CI sur tag, sommes SHA-256, signature cosign keyless + attestation de provenance, SBOM CycloneDX | Workflow `Release`, `SECURITY.md` |
| Accès non surveillé à la machine | Verrouillage manuel, verrouillage auto sur inactivité (sauvegarde préalable) | `SettingsDialog.test.ts`, `page.test.ts` ; verrouillage veille/OS à venir |

## 4. Hors périmètre / risques résiduels

- Sécurité physique de la machine, keyloggers/malware avec accès mémoire à
  l'exécution, compromission de l'OS ou du firmware.
- Attaquant connaissant déjà les facteurs maîtres.
- Synchronisation cloud (non intégrée) : Copie/dépôt du `.kdbx` vers un service
  tiers = hors périmètre, le chiffrement KDBX restant la seule protection.
- Compromission du navigateur ou du profil utilisateur : un attaquant avec
  accès au profil peut lire `storage.local` (jeton d’appairage) ou la mémoire
  du service worker ; il peut alors demander des identifiants tant que
  l’application est déverrouillée et non révoquée. La révocation dans Réglages
  et le verrouillage automatique limitent cette fenêtre.
- Extensions chargées localement (zips non signés par les stores en 1.1) :
  l’utilisateur doit vérifier la provenance (release GitHub + sommes signées) ;
  la publication sur les stores est planifiée séparément.
- HIBP opt-in (k-anonymity) différé en 1.2 : aucune requête réseau en 1.1.
- `chrono` 0.4.45 (RUSTSEC-2026-0543 « unmaintained », transitif via
  `keepass`) sans vulnérabilité connue, accepté et documenté dans `deny.toml` /
  `.cargo/audit.toml`.
- Écarts de couverture listés dans `docs/ASVS.md` (pas d'audit externe encore,
  Windows/macOS en 1.5, HIBP en 1.2).

## 5. Périmètre proposé pour un audit externe

1. **Cœur cryptographique et format** : `crates/crypte-core` (KDBX, KDF,
   validation d'en-tête, rekey, sauvegarde atomique), revue de l'usage de
   `keepass` et gestion des secrets en mémoire.
2. **Backend Tauri** : `app/src-tauri/src/lib.rs`, capacités/permissions,
   commandes IPC, validation des entrées, configuration et fichiers `0600`.
   **Pont navigateur** : `crates/crypte-bridge`, `app/src-tauri/src/browser_ipc.rs`
   (socket Unix, appairage, hôte de messagerie natif) et `extension/`
   (Manifest V3, content script, service worker, popup).
3. **Frontend et CSP** : `app/src`, CSP `tauri.conf.json`, absence
   d'injection, presse-papiers, verrouillage.
4. **Supply chain et release** : workflows GitHub, `deny.toml`, scripts
   d'installation/mise à jour, signatures/SBOM, reproductibilité.
5. **Tests et fuzzing** : pertinence des cas de test, limites du fuzzer,
   couverture des scénarios hostiles.

## 6. Comment reproduire les vérifications

```sh
make check && make security
make interop   # nécessite keepassxc-cli
make fuzz      # nécessite nightly + cargo-fuzz
npm --prefix app test
make test-extension   # compilation TypeScript + tests Node de l'extension
./scripts/test-install.sh   # cycle installation/désinstallation des manifestes natifs
```
