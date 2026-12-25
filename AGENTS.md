# AGENTS.md — Guide des agents travaillant sur Crypte

Ce fichier décrit les conventions du dépôt pour tout agent (humain ou IA) qui
modifie le code. Il fait foi en cas de doute : en cas de contradiction avec un
autre document, c'est la procédure de release ci-dessous qui prime.

## 1. Le projet en bref

Crypte est un gestionnaire de mots de passe **local-first, zero-knowledge et
à code source disponible** (licence personnalisée MITNC-1.0, voir `LICENSE`).
Le coffre est un fichier `.kdbx` standard (KeePass 2 / KeePassXC) : pas de
compte, pas de serveur, pas de télémétrie.

- **Cœur** : Rust, crate `keepass` (lecture/écriture KDBX 4.1), `crates/crypte-core/`
- **Desktop** : Tauri 2, `app/src-tauri/`
- **UI** : Svelte 5 + design tokens Material 3, `app/src/`
- **Cible actuelle** : desktop Linux (l'AppImage est le livrable)
- **Langue** : commentaires, messages UI et documentation en **français**

## 2. Structure

```
crypte/
├── crates/crypte-core/   # cœur Rust : vault/, transfer/, atomic.rs, password.rs
├── fuzz/                 # cibles cargo-fuzz (hors workspace, nightly)
├── app/                  # application Tauri 2
│   ├── src/              # frontend Svelte (routes, composants par domaine, api, tokens)
│   ├── src-tauri/        # state/config/session + commands/ et icônes
│   ├── e2e/              # parcours natifs WebDriver isolés
│   └── static/           # polices et logos servis par le frontend
├── scripts/              # build, installation, contrats, versions, E2E, sécurité, fuzz
├── .github/workflows/    # release.yml (releases sur tag v*) + security.yml (audit, interop, fuzz, E2E)
└── Makefile              # build / dev / check / install / update / uninstall / security / test-e2e
```

## 3. Commandes

```sh
make dev        # app desktop en dev (Vite + Tauri)
make build      # release locale : AppImage + binaire dans dist/
make check      # fmt --check + clippy -D warnings + tests Rust + svelte-check + tests d'install
make test       # tests Rust uniquement
cargo test -p crypte-core   # cœur Rust seul
make install    # installe l'AppImage de dist/ (rebuild si vide)
make update     # rebuild complet puis réinstallation locale
make uninstall  # désinstalle (les coffres .kdbx ne sont jamais touchés)
make security   # cargo audit + cargo deny + tests sécurité + interop KeePassXC
make interop    # interopérabilité KDBX avec keepassxc-cli
make fuzz       # fuzzing KDBX (nightly + cargo-fuzz, FUZZ_SECONDS=60)
make test-ui    # tests UI Vitest + Testing Library + axe-core
make test-e2e   # vrai binaire + KDBX temporaire (tauri-driver + WebKitWebDriver)
make sbom       # SBOM CycloneDX dans dist/ (cargo-cyclonedx requis)
cargo bench -p crypte-core --bench vault_bench  # mesures 5 000 entrées
```

**Avant tout commit : `make check` doit passer intégralement** (zéro warning
clippy, zéro erreur svelte-check, tous les tests verts). Ne jamais committer un
`make check` rouge.

**Pipeline GitHub toujours verte** : `make check` ne remplace pas les checks
distants. Après chaque push, identifier le run du commit avec
`gh run list --branch <branche>` puis l'inspecter avec `gh run view <id>`.
Ne jamais merger ou déclarer un changement livré avec une pipeline rouge,
incomplète ou sans checks : corriger la cause, relancer le workflow et vérifier
qu'il est vert. Ne jamais désactiver un contrôle pour masquer un échec.

## 4. Versionnement

La version est déclarée à **quatre endroits** qui doivent rester synchronisés :

1. `Cargo.toml` → `[workspace.package] version`
2. `app/package.json` → `version`
3. `app/package-lock.json` → `version` (racine + `packages[""]`, 2 occurrences)
4. `app/src-tauri/tauri.conf.json` → `version`

`Cargo.lock` est mis à jour automatiquement par `cargo` (ne pas l'éditer à la main).

Schéma `MAJEUR.MINEUR.CORRECTIF` : correctif pour un fix, mineur pour une
fonctionnalité, majeur pour une rupture.

## 5. Règle d'or : TOUJOURS tag + release

> **Tout changement livrable poussé sur `main` doit être taggé et publié en
> release GitHub. Aucun tag ne doit rester sans release.**

Procédure obligatoire, dans cet ordre :

1. Bumper la version (4 endroits ci-dessus) si le changement est livrable.
2. `make check` → vert.
3. `git add -A` puis commit (voir style §6).
4. `git push origin main`.
5. `git tag vX.Y.Z` sur le commit poussé (tag **léger**, comme l'historique),
   puis `git push origin vX.Y.Z`.
6. Vérifier que les workflows **Security** et **Release** se déclenchent et
   réussissent : `gh run list --workflow=security.yml --limit 1`,
   `gh run list --workflow=release.yml --limit 1`, puis `gh run view <id>`.
7. Vérifier la release : `gh release list --limit 3` (le tag doit y figurer).

Le tag `vX.Y.Z` **déclenche** `.github/workflows/release.yml`, qui construit
l'AppImage, calcule les sommes SHA-256 et publie la release GitHub. Sans push
du tag, il n'y a pas de release : c'est l'oubli à ne jamais commettre.

Règles complémentaires :

- **Ne jamais déplacer ni réutiliser un tag publié** (pas de `--force` sur les
  tags) : une release publiée est immuable ; en cas d'erreur, publier une
  nouvelle version corrective.
- **Jamais de force-push** sur `main`.
- Si un tag existe sans release (CI échouée, tag posé sans push...) : rattraper
  en créant la release manquante (`gh release create vX.Y.Z --generate-notes`
  en dernier recours, ou en corrigeant puis relançant la CI).
- **Exception** : un changement purement documentaire (ex. ce fichier) peut
  être poussé sans bump ni tag, sauf demande explicite de l'utilisateur.
- Après livraison, réinstaller en local avec `make update` si l'utilisateur le
  demande (ou si la demande implique d'utiliser la nouvelle version).

## 6. Commits

- Sujet court à l'impératif, en français, style conventionnel :
  `feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`
- Corps en puces pour les changements non triviaux (quoi + pourquoi).
- Un commit = un changement cohérent ; ne pas mélanger refactor et feature.
- Ne jamais committer de secret, de `.env`, de coffre `.kdbx` de test ou
  d'artefact de build (`dist/`, `target/`, `build/` sont ignorés).

## 7. Design system (OpenDesign)

Les tokens et logos viennent du projet OpenDesign **« crypte design »**
(système tonal vivid : cobalt/cyan/violet, schémas `calcaire` clair / `encre` sombre) :

- `app/src/lib/design/tokens.css` est une **copie** de `assets/tokens.css` du
  projet OpenDesign ; seules adaptations autorisées : commentaire d'en-tête et
  URLs `@font-face` préfixées par `/fonts/`.
- Les logos de `app/static/logo/` sont des copies de `assets/logo/` du projet
  OpenDesign ; après mise à jour, régénérer les icônes Tauri :
  `cd app && npm run tauri -- icon <chemin absolu>/crypte-icon-1024.png`
  (supprimer ensuite `icons/android/` et `icons/ios/`, inutiles en desktop).
- `app/src/app.css` contient les primitives communes (boutons, champs, chips…) :
  ne pas dupliquer un composant déjà défini, s'aligner sur la charte. Les styles
  propres à un écran restent scopés dans son composant Svelte.

## 8. Conventions de code

- **Rust** : `cargo fmt`, clippy sans warning, erreurs typées (`thiserror`),
  aucun log de secret, `zeroize`/`secrecy` pour les données sensibles,
  écriture atomique des coffres.
- **Svelte** : composants dans `app/src/lib/components/`, API Tauri typée dans
  `app/src/lib/api.ts`, état local `$state`/`$derived`, styles scopés dans le
  composant ; classes globales uniquement si partagées (app.css). Imports `#lib/`
  avec extension `.ts` pour les modules TypeScript.
- **Tauri** : commandes groupées dans `app/src-tauri/src/commands/`, enregistrées
  dans `generate_handler!` de `lib.rs`, paramètres en `snake_case` côté Rust et
  camelCase côté `invoke` (Tauri convertit). Erreurs `{ code, message }` typées
  dans `error.rs`, normalisées en `ApiError` côté frontend.
- **Accessibilité** : `aria-label` sur les boutons icône, focus visible,
  contrastes M3, pas d'information portée par la couleur seule.

## 9. Sécurité

- Le mot de passe maître et les clés ne quittent jamais la machine et ne sont
  jamais loggés ; ne pas les exposer dans les messages d'erreur.
- Les fichiers clés sont lus en octets bruts et zéroïsés après usage.
- Toute nouvelle commande Tauri qui touche au coffre doit valider ses entrées
  et préserver l'écriture atomique + backup.
- Signaler toute faille via `SECURITY.md` (politique de divulgation).
