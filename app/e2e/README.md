# E2E natif Tauri / WebDriver

Harnais Linux isolé qui lance le **vrai binaire debug** de Crypte avec
`tauri-driver`, `WebKitWebDriver` et un client W3C WebDriver classique via
WebdriverIO. Vitest tourne en `environment: "node"`, avec un worker unique
(`maxWorkers: 1`, `fileParallelism: false`, `maxConcurrency: 1`).

## Installation manuelle des prérequis

Le script ne télécharge et n'installe **rien**. Sur Debian/Ubuntu, les paquets
système sont à installer séparément (`webkit2gtk-driver`, `xvfb` et les
dépendances Tauri déjà documentées par le projet). Les deux ajouts propres à ce
harnais sont :

```sh
cargo install tauri-driver --version 2.2.0 --locked
npm --prefix app install --save-dev --save-exact webdriverio@10.2.0
```

`webdriverio@10.2.0` est la **seule dépendance JS supplémentaire**. Sa version
est volontairement épinglée ; les plages Node supportées sont celles de ce
package (Node 22.23.4+, 24.22.1+ ou 26.12.1+ dans la branche majeure
correspondante). `TAURI_DRIVER` et `WEBKIT_WEB_DRIVER` peuvent contenir des
chemins absolus de remplacement.

Ces packages sont uniquement des **devDependencies** : ils ne sont pas inclus
dans l’AppImage. `npm audit` peut signaler des avis modérés dans les parseurs de
sélecteurs ou de globs de WebdriverIO ; les sélecteurs du harnais sont statiques
et locaux. `make security` bloque les vulnérabilités hautes et critiques.

## Lancement

Avec un display :

```sh
./scripts/test-e2e.sh
```

Sous une CI Linux sans display :

```sh
xvfb-run -a -s "-screen 0 1400x1000x24" ./scripts/test-e2e.sh
```

Le script vérifie les exécutables, la version de Node et de WebdriverIO ainsi
que `DISPLAY`, puis échoue avec une commande manuelle explicite si un prérequis
manque. Il construit le binaire debug de manière incrémentale avec
`npm --prefix app run tauri build -- --debug --no-bundle` et utilise des chemins
absolus pour le binaire, les drivers, le KDBX et la configuration Vitest.

## Isolation et cycle de vie

- `scripts/test-e2e.sh` crée un répertoire `crypte-e2e-XXXXXXXX`, un KDBX
  synthétique avec `crates/crypte-core/examples/make_e2e_vault.rs`, puis un
  HOME et des XDG utilisateurs jetables. Les mots de passe sont des constantes
  synthétiques lues depuis l'environnement, jamais des arguments et jamais
  journalisés.
- Le `XDG_CONFIG_HOME/dev.crypte.app/last-vault.txt` du lancement pointe vers ce
  KDBX. `settings.json` contient `auto_lock_minutes: 0` et
  `clear_clipboard_on_lock: false` (ainsi que le délai presse-papiers requis),
  ce qui évite verrouillage automatique et dialogue presse-papiers.
- Avant **chaque** test, `harness.ts` copie le KDBX modèle et crée un nouveau
  HOME, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`,
  `XDG_STATE_HOME`, `XDG_RUNTIME_DIR` et `TMPDIR`. Il réécrit `last-vault.txt`
  et `settings.json` dans ce contexte. Les tests ne partagent donc ni coffre,
  ni configuration, ni état WebKit.
- Les secrets sont retirés de l'environnement transmis au driver et à l'app.
  `tauri-driver` est lancé sur deux ports libres de loopback dans un nouveau
  groupe de processus. `afterEach` tente `deleteSession`, puis termine le groupe
  complet (driver intermédiaire, WebKitWebDriver et application) et supprime le
  contexte. Les signaux et l'événement `exit` ont un nettoyage de secours ; le
  trap du script supprime enfin tout le répertoire jetable.
- WebdriverIO est en `logLevel: "silent"` et en WebDriver classic
  (`wdio:enforceWebDriverClassic`) pour éviter la négociation BiDi non supportée
  par certains WebKitWebDriver Linux. `GDK_BACKEND=x11` est imposé car la
  définition de `XDG_RUNTIME_DIR` ferait sinon préférer Wayland à GTK. Les
  textes sont lus par `execute`/`textContent`, car l'endpoint `getText` de
  WebKitGTK peut retourner une chaîne vide. Les clics sont précédés d'un
  contrôle `elementFromPoint` et utilisent `execute`, car l'endpoint de clic
  WebKit est intermittent ; un véritable recouvrement fait toujours échouer le
  test. Sur écran étroit, le détail est fermé par son bouton « Retour à la
  liste » avant d’atteindre la navigation. Les contrôles de secrets dans le
  DOM ne retournent que des booléens, jamais le HTML ou les valeurs.

## Couverture

`crypte.e2e.test.ts` couvre :

1. mauvais puis bon mot de passe, liste des deux entrées et détail ;
2. révélation d'un secret, verrouillage, absence de tous les marqueurs secrets
   dans le HTML et les champs, puis réouverture ;
3. création et édition d'une entrée via le `<dialog>` HTML, sauvegarde par
   Ctrl+S, vérification du changement du fichier chiffré, recherche, puis
   réouverture et contrôle de la persistance.

## Limites volontaires

- Linux desktop uniquement ; pas de prétention de support macOS/Windows.
- **Aucun file chooser GTK n'est piloté.** Ouverture/création d'un coffre par
  dialogue natif, choix de fichier clé et pièces jointes natives sont hors
  scope. Le coffre existe déjà et est présélectionné ; seuls les formulaires et
  le `<dialog>` HTML de l'entrée sont automatisés.
- Les sélecteurs sont couplés à l'UI Svelte actuelle et devront suivre ses
  refactorings. Le harnais ne remplace ni les tests unitaires ni `make check`.
- L'exécution réelle nécessite les prérequis natifs et un display ; une simple
  vérification syntaxique ne démontre pas le bon fonctionnement de WebKit.

## Intégration

- `webdriverio@10.2.0` est épinglé dans les devDependencies et le lockfile.
- `make test-e2e` lance le harnais séparément de `make check`, qui effectue
  également le typecheck dédié via `npm --prefix app run check:e2e`.
- Le job `e2e` de `.github/workflows/security.yml` installe Xvfb,
  WebKitWebDriver et `tauri-driver` 2.2.0 avant d'exécuter les parcours.
- Le workflow Release rejoue ces tests natifs après `make check` et avant de
  construire l'AppImage : un échec E2E bloque donc la publication.
