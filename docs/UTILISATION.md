# Guide d’utilisation de Crypte

Crypte est un gestionnaire de mots de passe **local-first** : ton coffre est un
fichier `.kdbx` standard (KeePass 2 / KeePassXC) sur ta machine. Aucun compte,
aucun serveur, aucune télémétrie.

## 1. Ouvrir ou créer un coffre

- **Créer** : choisis un emplacement pour le `.kdbx`, définis un mot de passe
  maître et/ou un fichier clé (32 octets aléatoires généré par Crypte, ou
  n’importe quel fichier KeePass).
- **Ouvrir** : sélectionne un `.kdbx` existant (KDBX 3.x et 4.x sont lus, le
  fichier est réécrit en KDBX 4.1 à la sauvegarde). Le dernier coffre est
  mémorisé avec son fichier clé associé.
- Le mot de passe maître n’est jamais stocké ni journalisé. S’il est perdu
  (sans autre facteur), le coffre est **irrécupérable** : c’est le principe
  zero-knowledge.

## 2. Entrées et navigation

- **Vues du coffre** : barre latérale (ou navigation mobile) avec **Toutes
  les entrées**, **Favoris**, **À vérifier** et **Récents**, plus les outils
  **Générateur** et **Réglages**. Des filtres rapides sont aussi disponibles
  au-dessus de la liste.
- **Entrées** : titre, identifiant, mot de passe, site web, notes.
- **Dossiers** : création, renommage, suppression, déplacement d’entrées par
  glisser-déposer (section Dossiers de la barre latérale ; sélecteur sur
  mobile).
- **Recherche instantanée** sur le titre, l’identifiant, l’URL, les notes, les
  tags, les champs personnalisés et le chemin du dossier. Raccourci
  **Ctrl/⌘ + K** : palette de commandes (actions et entrées).
- **Tags et favoris** : tagues les entrées (séparés par des virgules dans
  l’éditeur) et marque-les comme favorites avec l’étoile ; elles apparaissent
  dans la vue **Favoris**.
- **Champs personnalisés** : ajoute des champs protégés ou non (PIN, question
  secrète, numéro de compte…).
- **Historique** : chaque modification archive la version précédente dans
  l’historique KDBX ; le détail d’une entrée permet de restaurer une version.
- **Pièces jointes** : ajout, export et suppression (protégées dans le coffre,
  limite 25 Mio).
- **TOTP** : renseigne une URI `otpauth://` dans le champ TOTP. Le code courant
  et son compte à rebours s’affichent dans le détail, avec copie automatique.
  Compatible avec les entrées TOTP KeePassXC.
- **Générateur** : page dédiée (longueur 8–48, majuscules/chiffres/symboles,
  option « éviter les caractères ambigus », entropie et force estimées) avec
  application directe du mot de passe généré à une entrée existante.

## 3. Réglages et verrouillage

Page **Réglages** (barre latérale ou navigation mobile) :

- **Apparence** : cartes de choix du thème Clair (calcaire) / Sombre (encre) ;
  bouton de bascule rapide dans la barre latérale, la barre supérieure et
  l’écran de verrouillage.
- **Sécurité & confidentialité** : verrouillage automatique par inactivité (ou
  jamais), délai d’effacement du presse-papiers (5 à 120 s), effacement du
  presse-papiers au verrouillage, verrouillage immédiat et accès rapide aux
  mots de passe à vérifier.
- En cas de verrouillage automatique, le coffre est sauvegardé si nécessaire,
  puis les brouillons non soumis de l’éditeur et l’état sensible de l’interface
  sont purgés.
- Le verrouillage manuel demande confirmation avant d’abandonner un brouillon ;
  la fermeture de la fenêtre demande quoi faire des modifications non
  enregistrées (enregistrer, abandonner ou annuler).
- Les réglages sont stockés localement (`settings.json`, permissions `0600`),
  jamais de secret dedans.

## 4. Sécurité du coffre et sauvegardes `.bak`

- **Changer les facteurs de protection** : nouveau mot de passe maître et/ou
  nouveau fichier clé. Le coffre est ré-chiffré atomiquement ; le `.bak`
  roulant lié à l’ancien facteur est supprimé. S’il existe des instantanés
  horodatés, Crypte vous demande explicitement de **les supprimer** (recommandé :
  aucune copie ouvrable avec l’ancien facteur) ou de **les conserver** (ils
  restent alors ouvrables avec l’ancien facteur et ne pourront pas être
  restaurés avec le nouveau).
- **Sauvegarde `.bak` roulante** : chaque sauvegarde conserve la version
  précédente dans `<coffre>.kdbx.bak` (permissions `0600`). Le bouton
  « Restaurer la sauvegarde .bak » remplace le coffre courant par cette version
  après vérification qu’elle s’ouvre avec les facteurs actuels.
- **Instantanés `.bak` horodatés (faciles)** : dans **Réglages → Sauvegardes
  `.bak`**, le bouton « Créer un `.bak` maintenant » (ou l’icône de sauvegarde
  de la barre supérieure, ou la palette `Ctrl/⌘ + K` → « Créer une sauvegarde
  `.bak` ») crée en un clic une copie chiffrée voisine du coffre nommée
  `<coffre>.kdbx.AAAA-MM-JJ-HHMMSS.bak` (permissions `0600`). Les modifications
  en attente sont d’abord enregistrées pour que l’instantané corresponde à
  l’état affiché. La liste affiche la date, le nom et la taille, avec
  **Restaurer** et **Supprimer** :
  - restaurer remplace le coffre courant après validation avec les facteurs
    actuels et crée d’abord un instantané de sécurité de l’état remplacé
    (restauration réversible) ; une sauvegarde protégée par un ancien facteur
    est refusée sans toucher au coffre ;
  - supprimer retire uniquement le fichier régulier correspondant (aucune
    suppression automatique des instantanés manuels) ;
  - les instantanés sont des copies chiffrées KDBX telles quelles, ouvrables
    aussi avec KeePassXC, sans aucun secret en clair.

## 5. Import / export

- **Exporter en JSON** : export complet (groupes, tags, favoris, champs
  personnalisés, OTP, notes).
- **Exporter en CSV** : colonnes compatibles KeePassXC (`Group`, `Title`,
  `Username`, `Password`, `URL`, `Notes`, `Tags`, `OTP`). Les tags simples
  restent séparés par `;` ; une cellule JSON est utilisée uniquement lorsqu’un
  tag contient un séparateur, un guillemet ou un crochet, afin de préserver sa
  valeur lors d’un round-trip Crypte. Pour échanger ces cas particuliers avec
  un autre logiciel, privilégie l’export JSON.
- **Importer en JSON/CSV** : importe un export Crypte ou un CSV KeePassXC,
  y compris les anciens tags séparés par `;` ou `,`. Les espaces des valeurs
  sont conservés : ils sont significatifs dans les mots de passe et les notes.
  Les doublons (même groupe, titre, identifiant et URL) sont ignorés ; un
  rapport indique les entrées importées, ignorées et les erreurs. L’import est
  enregistré avec un backup `.bak` de la version précédente.
- ⚠️ **Les exports contiennent les secrets en clair.** Crypte demande une
  confirmation, écrit le fichier atomiquement avec des permissions propriétaire
  (`0600`) et ne réalise jamais d’export automatique.

## 6. Audit local

La vue **À vérifier** (barre latérale ou filtre au-dessus de la liste) analyse
le coffre **localement** et filtre les entrées à risque ; le détail d’une
entrée concernée affiche une alerte avec un bouton **Générer** :

- les mots de passe **faibles** (score local, liste de mots de passe courants) ;
- les mots de passe **réutilisés** sur plusieurs entrées ;
- les mots de passe **anciens** (plus de 180 jours) ;
- le nombre d’entrées **sans TOTP**.

Le résumé de l’audit est aussi visible dans **Réglages → Sécurité &
confidentialité**. Aucune donnée n’est envoyée sur Internet : la vérification
de fuites en ligne (Have I Been Pwned, k-anonymity) n’est **pas activée** dans
cette version et reste prévue comme option explicite ultérieure (1.2).

## 7. Confidentialité et fichiers

- Aucune requête réseau, aucune télémétrie.
- Coffres, sauvegardes roulantes et instantanés `.bak` horodatés, fichiers
  clés, exports et réglages sont écrits avec des permissions propriétaire
  (`0600` sur Unix) et de façon atomique.
- Les coffres `.kdbx` restent lisibles par KeePassXC / KeePass 2 ; tester
  l’ouverture dans KeePassXC après un import ou une modification inhabituelle
  est une bonne pratique.
