//! Fichiers clés KDBX : chargement (zéroïsé au drop) et génération.

use std::path::Path;

use rand::TryRngCore;
use secrecy::{ExposeSecret, SecretSlice};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// Contenu brut d'un fichier clé.
///
/// Le fichier clé n'est pas un secret au sens du mot de passe maître seul
/// (KeePass accepte n'importe quel fichier), mais il est traité comme tel :
/// zéroïsé au drop et jamais journalisé.
#[derive(Clone)]
pub struct KeyFile {
    data: SecretSlice<u8>,
    /// Chemin d'origine, uniquement pour les messages d'erreur.
    name: Option<String>,
}

impl std::fmt::Debug for KeyFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyFile")
            .field("len", &self.data.expose_secret().len())
            .field("name", &self.name)
            .finish()
    }
}

impl KeyFile {
    /// Charge un fichier clé depuis le disque.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        // Un dossier ou un fichier absent donne une erreur de lecture explicite.
        let data = std::fs::read(path)?;
        if data.is_empty() {
            return Err(Error::KeyFile("le fichier clé est vide".into()));
        }
        Ok(Self {
            data: SecretSlice::from(data.into_boxed_slice()),
            name: Some(path.display().to_string()),
        })
    }

    /// Construit un fichier clé à partir de données brutes (tests, import).
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.is_empty() {
            return Err(Error::KeyFile("le fichier clé est vide".into()));
        }
        Ok(Self {
            data: SecretSlice::from(data.to_vec().into_boxed_slice()),
            name: None,
        })
    }

    /// Contenu brut du fichier.
    pub fn as_bytes(&self) -> &[u8] {
        self.data.expose_secret()
    }

    /// Chemin d'origine, s'il est connu.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// Vérifie qu'un fichier clé est lisible sans le conserver (contrôle UI
/// « ce fichier est-il utilisable ? »).
pub fn check_keyfile(path: impl AsRef<Path>) -> Result<()> {
    KeyFile::load(path).map(|_| ())
}

/// Lance un dé de 32 octets cryptographiques et l'écrit dans `path`.
///
/// C'est le format recommandé par KeePass pour un fichier clé (`.keyx` /
/// `.key` binaire) : la crate dérive alors la clé directement des octets.
/// Le fichier est créé avec les permissions propriétaire (`0600` sur Unix) :
/// un fichier clé est un facteur d'authentification, pas un fichier public.
pub fn generate_keyfile(path: impl AsRef<Path>) -> Result<()> {
    use std::io::Write;

    let mut bytes = Zeroizing::new([0u8; 32]);
    rand::rngs::OsRng
        .try_fill_bytes(&mut bytes[..])
        .map_err(|e| Error::KeyFile(format!("génération aléatoire : {e}")))?;
    let path = path.as_ref();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    // Un fichier clé préexistant avec des permissions trop larges est resserré.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(&bytes[..])?;
    file.sync_all()?;
    Ok(())
}

/// Relit un fichier pour vérification (tests).
#[cfg(test)]
fn read_all(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    Ok(std::fs::read(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_keyfile_is_rejected() {
        assert!(KeyFile::from_bytes(&[]).is_err());
    }

    #[test]
    fn generated_keyfile_is_32_random_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("coffre.key");
        generate_keyfile(&path).unwrap();
        let bytes = read_all(&path).unwrap();
        assert_eq!(bytes.len(), 32);
        assert_ne!(bytes, vec![0u8; 32]);

        // Deux fichiers clés générés ne doivent jamais être identiques.
        let other = dir.path().join("autre.key");
        generate_keyfile(&other).unwrap();
        assert_ne!(bytes, read_all(&other).unwrap());
    }

    #[test]
    fn loading_a_missing_or_directory_path_fails() {
        let dir = tempfile::tempdir().unwrap();
        assert!(KeyFile::load(dir.path().join("absent.key")).is_err());
        assert!(KeyFile::load(dir.path()).is_err());
    }
}
