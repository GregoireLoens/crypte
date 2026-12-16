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

## Bonnes pratiques du projet

- Aucun secret (mot de passe maître, fichier clé, contenu du coffre) n'est
  journalisé ni transmis.
- Chiffrement et déchiffrement 100 % locaux, via la crate `keepass`.
- Écriture atomique des coffres (fichier temporaire + renommage), backup
  atomique `.bak` de la version précédente et permissions propriétaire `0600`.
- CSP stricte dans l'application (scripts inline hashés par Tauri, aucun
  `'unsafe-inline'`).
- Zéro télémétrie, zéro analytics tiers.
- Builds de release construits par CI et vérifiables par somme SHA-256.
