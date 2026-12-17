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

## 2. Entrées et dossiers

- **Entrées** : titre, identifiant, mot de passe, site web, notes.
- **Dossiers** : création, renommage, suppression, déplacement d’entrées par
  glisser-déposer.
- **Recherche instantanée** sur le titre, l’identifiant, l’URL, les notes, les
  tags, les champs personnalisés et le chemin du dossier.
- **Tags et favoris** : tagues les entrées (séparés par des virgules dans
  l’éditeur) et marque-les comme favorites avec l’étoile.
- **Champs personnalisés** : ajoute des champs protégés ou non (PIN, question
  secrète, numéro de compte…).
- **Historique** : chaque modification archive la version précédente dans
  l’historique KDBX ; le détail d’une entrée permet de restaurer une version.
- **Pièces jointes** : ajout, export et suppression (protégées dans le coffre,
  limite 25 Mio).
- **TOTP** : renseigne une URI `otpauth://` dans le champ TOTP. Le code courant
  et son compte à rebours s’affichent dans le détail, avec copie automatique.
  Compatible avec les entrées TOTP KeePassXC.
- **Générateur** : longueur 8–64 caractères, minuscules/majuscules/chiffres/
  symboles, copie avec effacement automatique du presse-papiers.

## 3. Réglages et verrouillage

Menu **Réglages & sécurité** (barre latérale ou icône sur mobile) :

- **Général** : délai d’effacement du presse-papiers (5 à 120 s),
  verrouillage automatique par inactivité (ou jamais), effacement du
  presse-papiers au verrouillage.
- En cas de verrouillage automatique, les modifications en cours sont
  enregistrées avant le verrouillage.
- Le verrouillage manuel et la fermeture de la fenêtre demandent quoi faire
  des modifications non enregistrées (enregistrer, abandonner ou annuler).
- Les réglages sont stockés localement (`settings.json`, permissions `0600`),
  jamais de secret dedans.

## 4. Sécurité du coffre

- **Changer les facteurs de protection** : nouveau mot de passe maître et/ou
  nouveau fichier clé. Le coffre est ré-chiffré atomiquement ; les sauvegardes
  `.bak` ouvrables avec l’ancien facteur sont supprimées.
- **Sauvegarde `.bak`** : chaque sauvegarde conserve la version précédente
  dans `<coffre>.kdbx.bak` (permissions `0600`). Le bouton « Restaurer la
  sauvegarde .bak » remplace le coffre courant par cette version après
  vérification qu’elle s’ouvre avec les facteurs actuels.

## 5. Import / export

- **Exporter en JSON** : export complet (groupes, tags, favoris, champs
  personnalisés, OTP, notes).
- **Exporter en CSV** : colonnes compatibles KeePassXC (`Group`, `Title`,
  `Username`, `Password`, `URL`, `Notes`, `Tags`, `OTP`).
- **Importer en JSON/CSV** : importe un export Crypte ou un CSV KeePassXC. Les
  doublons (même groupe, titre, identifiant et URL) sont ignorés ; un rapport
  indique les entrées importées, ignorées et les erreurs. L’import est
  enregistré avec un backup `.bak` de la version précédente.
- ⚠️ **Les exports contiennent les secrets en clair.** Crypte demande une
  confirmation, écrit le fichier atomiquement avec des permissions propriétaire
  (`0600`) et ne réalise jamais d’export automatique.

## 6. Audit local

L’onglet **Audit** analyse le coffre **localement** et signale :

- les mots de passe **faibles** (score local, liste de mots de passe courants) ;
- les mots de passe **réutilisés** sur plusieurs entrées ;
- les mots de passe **anciens** (plus de 180 jours) ;
- le nombre d’entrées **sans TOTP**.

Les entrées signalées sont cliquables pour ouvrir leur détail. Aucune donnée
n’est envoyée sur Internet : la vérification de fuites en ligne (Have I Been
Pwned, k-anonymity) n’est **pas activée** dans cette version et reste prévue
comme option explicite ultérieure.

## 7. Confidentialité et fichiers

- Aucune requête réseau, aucune télémétrie.
- Coffres, backups, fichiers clés, exports et réglages sont écrits avec des
  permissions propriétaire (`0600` sur Unix) et de façon atomique.
- Les coffres `.kdbx` restent lisibles par KeePassXC / KeePass 2 ; tester
  l’ouverture dans KeePassXC après un import ou une modification inhabituelle
  est une bonne pratique.
