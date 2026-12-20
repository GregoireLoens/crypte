use keepass::DatabaseKey;
use secrecy::{ExposeSecret, SecretString};

use crate::error::{Error, Result};
use crate::keyfile::KeyFile;

/// Clé maîtresse d'un coffre : mot de passe, fichier clé, ou les deux.
///
/// KeePass combine les facteurs présents ; un coffre protégé par fichier clé
/// seul s'ouvre avec `Credentials::default().with_keyfile(..)` (mot de passe
/// vide, qui n'entre pas dans la composition de la clé).
#[derive(Debug, Clone, Default)]
pub struct Credentials {
    password: Option<SecretString>,
    keyfile: Option<KeyFile>,
}

impl Credentials {
    /// Référence un mot de passe maître non vide.
    pub fn with_password(mut self, password: SecretString) -> Self {
        if !password.expose_secret().is_empty() {
            self.password = Some(password);
        }
        self
    }

    /// Ajoute un fichier clé (combiné au mot de passe s'il y en a un).
    pub fn with_keyfile(mut self, keyfile: KeyFile) -> Self {
        self.keyfile = Some(keyfile);
        self
    }

    /// Vrai si aucune clé n'est fournie (cas inutilisable).
    pub fn is_empty(&self) -> bool {
        self.password.is_none() && self.keyfile.is_none()
    }

    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    pub fn keyfile(&self) -> Option<&KeyFile> {
        self.keyfile.as_ref()
    }

    /// Fichier clé sous forme de [`SecretString`] (copie), si présent.
    pub fn keyfile_secret(&self) -> Option<SecretString> {
        self.keyfile
            .as_ref()
            .map(|k| SecretString::from(String::from_utf8_lossy(k.as_bytes()).into_owned()))
    }

    /// Refuse des credentials vides avec un message exploitable par l'UI.
    pub(super) fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Err(Error::InvalidCredentials(
                "mot de passe et/ou fichier clé requis".into(),
            ));
        }
        Ok(())
    }

    /// Reconstruit la [`DatabaseKey`] (by value côté crate) à chaque usage.
    pub(super) fn to_database_key(&self) -> Result<DatabaseKey> {
        self.validate()?;
        let mut key = DatabaseKey::new();
        if let Some(password) = &self.password {
            key = key.with_password(password.expose_secret());
        }
        if let Some(keyfile) = &self.keyfile {
            key = key.with_keyfile(&mut keyfile.as_bytes())?;
        }
        Ok(key)
    }
}
