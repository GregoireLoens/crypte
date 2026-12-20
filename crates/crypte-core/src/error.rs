//! Erreurs de crypte-core.

use std::path::Path;

// Primitive technique partagée par les sous-systèmes qui utilisent déjà ce
// module de base. Elle est générique sur l'erreur et ne dépend pas d'`error`,
// ce qui évite tout cycle ; elle reste strictement interne à la crate.
#[path = "atomic.rs"]
pub(crate) mod atomic;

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

    #[error("le fichier existe déjà — création refusée pour éviter un écrasement")]
    AlreadyExists,

    #[error("mot de passe ou fichier clé incorrect — vérifiez les deux facteurs")]
    WrongKey,

    #[error("fichier clé : {0}")]
    KeyFile(String),

    #[error("en-tête KDBX refusé : {0}")]
    InvalidHeader(String),

    #[error("paramètres KDF refusés : {0}")]
    InvalidKdf(String),

    #[error("entrée invalide : {0}")]
    InvalidEntry(String),

    #[error("pièce jointe invalide : {0}")]
    InvalidAttachment(String),

    #[error("aucune sauvegarde .bak disponible")]
    NoBackup,

    #[error("sauvegarde invalide : {0}")]
    InvalidBackup(String),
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
    keepass::db::DatabaseSaveError,
    keepass::db::DatabaseUpgradeError,
    keepass::db::DestinationGroupNotFoundError,
    keepass::db::MoveGroupError,
);

/// Clé composite (mot de passe et/ou fichier clé) erronée : cas le plus
/// fréquent à l'ouverture, on lui donne un message actionnable plutôt que
/// « Incorrect key » (anglais, technique) remonté par la crate.
impl From<keepass::db::DatabaseOpenError> for Error {
    fn from(e: keepass::db::DatabaseOpenError) -> Self {
        use keepass::db::DatabaseOpenError;
        use keepass::error::DatabaseKeyError;
        match e {
            DatabaseOpenError::Key(DatabaseKeyError::IncorrectKey) => Error::WrongKey,
            other => Error::Kdbx(other.to_string()),
        }
    }
}

/// Chemin du coffre concerné par une erreur (utile pour les messages UI).
pub fn context_path(err: &Error, path: &Path) -> String {
    format!("{err} (fichier : {})", path.display())
}
