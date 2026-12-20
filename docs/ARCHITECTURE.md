# Architecture de Crypte

Ce document décrit les frontières à préserver lors des refactorings. Les
commentaires et messages utilisateur sont en français.

## 1. Couches et dépendances

```text
Components Svelte / routes
          │  api.ts + errors.ts
          ▼
Commandes Tauri (app/src-tauri)
          │
          ▼
crypte-core (KDBX, CRUD, générateur, transferts, audit)
          │
          ▼
crate keepass et fichiers .kdbx locaux
```

- `crypte-core` ne dépend ni de Tauri ni de Svelte et n’émet aucun réseau.
- Tauri possède l’unique coffre ouvert dans `AppState`, protégée par un mutex.
- Le frontend ne lit jamais directement un `.kdbx` et ne conserve pas de secret
  dans `localStorage`.
- Les modules frontend utilisent les subpath imports `#lib/*` déclarés dans
  `app/package.json` ; les fichiers TypeScript sont importés avec leur extension.
- Les tokens de `app/src/lib/design/tokens.css` et les logos sont des copies
  OpenDesign : ne pas les modifier localement hors synchronisation prévue.

### Organisation des modules

- `crypte-core/src/vault/` sépare modèle, credentials, conversion, lookup,
  entrées, pièces jointes, groupes, sauvegardes et persistence. `transfer/`
  sépare modèle, codecs, export et import. `atomic.rs` est une feuille sans
  dépendance à `Vault`, et `password.rs` partage l'évaluation de robustesse.
- `app/src-tauri/src/` sépare `state.rs`, `config.rs`, `session.rs` et
  `commands/` par domaine. `lib.rs` conserve le bootstrap et la liste nue des
  commandes dans `generate_handler!`.
- `app/src/lib/vault/` contient les types et sélecteurs purs de la route ;
  `routes/page/session.ts` garde les invalidations. Les composants `vault/`,
  `settings/`, `lock/` et `entry-detail/` restent présentiels et reçus par props.
- Les dépendances vont des composants vers `api.ts`, puis vers Tauri et
  `crypte-core`. Aucun module core ne dépend de Tauri ou du frontend, et
  `atomic.rs` ne dépend ni de `Vault` ni de `transfer`.

## 2. Contrat des commandes

Les noms de commandes enregistrés dans `generate_handler!` et les enveloppes de
`app/src/lib/api.ts` doivent rester identiques. `node scripts/test-contracts.mjs`
compare les deux listes et les codes d’erreur Rust/TypeScript.

Les arguments de commande sont en `snake_case` côté Rust et en `camelCase` dans
`invoke`. Les structures sérialisées conservent leurs champs `snake_case`.

Les erreurs Tauri sont des objets :

```json
{ "code": "already_exists", "message": "message lisible par l’utilisateur" }
```

Codes stables : `locked`, `invalid_input`, `invalid_uuid`, `not_found`,
`already_exists`, `wrong_key`, `no_backup`, `io`, `internal`.

`api.ts` convertit toute rejection en `ApiError` via `errors.ts`. Le code métier
ne doit pas être déduit du texte localisé du message. Les messages ne doivent
jamais contenir de mot de passe, de clé ou de contenu de coffre.

`try_audit` et `try_list_backups` propagent les erreurs de lecture. Les anciennes
méthodes sans `try_` sont dépréciées et restent lossy uniquement pour compatibilité
externe ; le code first-party utilise les variantes strictes. Un fichier de
configuration absent utilise les valeurs par défaut, mais un JSON corrompu ou une
erreur I/O est remonté sans réécrire le fichier.

## 3. État frontend et sessions

La route conserve la collection canonique des entrées. Les résultats de
recherche, les filtres et l’audit sont des états dérivés distincts. Les états
d’audit sont `idle`, `loading`, `ready` et `error` ; une erreur ne doit jamais
être présentée comme un coffre sain ou vide.

Chaque ouverture/fermeture de session incrémente un jeton. Les requêtes
asynchrones capturent ce jeton et leur propre numéro de requête : une réponse
ancienne ne doit plus modifier une session ouverte ensuite. Le verrouillage
réussi purge les détails, brouillons, résultats et minuteurs sensibles.

## 4. Fichiers et secrets

- Coffres, sauvegardes, exports, fichiers clés et configuration sensible sont
  écrits atomiquement avec permissions `0600` sur Unix.
- Une sauvegarde roulante et des instantanés horodatés sont distincts.
- Les données sensibles utilisent `secrecy`/`zeroize` côté Rust. En JavaScript,
  la purge logique ne garantit pas l’effacement mémoire : il faut éviter les
  copies et les durées de vie inutiles.
- Aucun secret dans les logs, erreurs, tests versionnés ou artefacts de build.

## 5. Vérifications

```sh
make check       # versions, contrats, fmt, clippy, tests, build, installation
make security    # audits Rust/npm, deny, tests de sécurité et interop si disponible
make interop     # interop KeePassXC explicite
make test-e2e    # vrai binaire + KDBX temporaire (drivers natifs requis)
make fuzz        # fuzzing KDBX (nightly + cargo-fuzz)
cargo bench -p crypte-core --bench vault_bench
node scripts/version.mjs check [X.Y.Z]
node scripts/test-contracts.mjs
```

Avant tout commit, `make check` doit être vert. Une release est construite
uniquement après validation du tag semver et de l’égalité des versions dans les
manifests et lockfiles. Un tag publié n’est jamais déplacé.

### Tests natifs

`make test-e2e` lance le vrai binaire debug avec `tauri-driver` et
`WebKitWebDriver`. Chaque test utilise un KDBX synthétique et des répertoires
HOME/XDG jetables, avec `GDK_BACKEND=x11` pour rester compatible avec X11 et
Xvfb. Les secrets restent hors des logs et les processus sont nettoyés par
groupe. Les file choosers GTK ne sont pas pilotés ; ils restent couverts par les
tests unitaires avec dialogues mockés.

## 6. Règles de refactoring

- Ajouter le test de régression avant de déplacer ou factoriser du code.
- Conserver les API publiques et les formats de fichiers sauf migration explicite.
- Faire de petits commits cohérents, sans mélanger correction et refactoring.
- Mesurer les performances sur un coffre de 5 000 entrées avant d’optimiser.
- Ne pas réécrire le parseur défensif KDBX dans un chantier de propreté.
