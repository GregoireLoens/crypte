//! Erreurs de crypte-core.

use std::path::Path;

/// Résultat standard de crypte-core.
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("kdbx: {0}")]
    Kdbx(String),

    #[error("entrée introuvable : {0}")]
    EntryNotFound(uuid::Uuid),

    #[error("groupe introuvable : {0}")]
    GroupNotFound(String),

    #[error("opération invalide sur les groupes : {0}")]
    InvalidGroupOperation(String),

    #[error("options de génération invalides : {0}")]
    InvalidPasswordOptions(String),

    #[error("credentials invalides : {0}")]
    InvalidCredentials(String),

    #[error("fichier clé : {0}")]
    KeyFile(String),
}

// La crate `keepass` n'a pas d'erreur unifiée : on convertit chaque type
// rencontré dans crypte-core.
macro_rules! impl_keepass_from {
    ($($t:ty),+ $(,)?) => {
        $(
            impl From<$t> for Error {
                fn from(e: $t) -> Self {
                    Error::Kdbx(e.to_string())
                }
            }
        )+
    };
}

impl_keepass_from!(
    keepass::db::DatabaseOpenError,
    keepass::db::DatabaseSaveError,
    keepass::db::DatabaseUpgradeError,
    keepass::db::DestinationGroupNotFoundError,
    keepass::db::MoveGroupError,
);

/// Chemin du coffre concerné par une erreur (utile pour les messages UI).
pub fn context_path(err: &Error, path: &Path) -> String {
    format!("{err} (fichier : {})", path.display())
}
