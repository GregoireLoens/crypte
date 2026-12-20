//! Erreurs stables exposées par les commandes Tauri.
//!
//! Seuls un code et un message sont sérialisés : les erreurs sources et les
//! credentials ne sont jamais conservés dans cette structure.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Code stable permettant à l'interface de réagir sans analyser le message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandErrorCode {
    Locked,
    InvalidInput,
    InvalidUuid,
    NotFound,
    AlreadyExists,
    WrongKey,
    NoBackup,
    Io,
    Internal,
}

/// Erreur sérialisable retournée par une commande Tauri.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: CommandErrorCode,
    pub message: String,
}

impl CommandError {
    pub fn new(code: CommandErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// Indique qu'aucune opération sur le coffre n'est possible avant ouverture.
    pub fn locked(message: impl Into<String>) -> Self {
        Self::new(CommandErrorCode::Locked, message)
    }

    /// Indique une entrée ou un format refusé par la validation.
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(CommandErrorCode::InvalidInput, message)
    }

    /// Indique une défaillance interne ou une configuration indisponible.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(CommandErrorCode::Internal, message)
    }

    /// Ajoute le même contexte de fichier que `crypte-core`, sans perdre le code.
    pub fn with_path(mut self, path: &Path) -> Self {
        self.message = format!("{} (fichier : {})", self.message, path.display());
        self
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CommandError {}

impl From<crypte_core::Error> for CommandError {
    fn from(error: crypte_core::Error) -> Self {
        use crypte_core::Error;

        let code = match &error {
            Error::Io(_) => CommandErrorCode::Io,
            Error::Kdbx(_) => CommandErrorCode::InvalidInput,
            Error::EntryNotFound(_) | Error::GroupNotFound(_) => CommandErrorCode::NotFound,
            Error::InvalidGroupOperation(_)
            | Error::InvalidPasswordOptions(_)
            | Error::InvalidCredentials(_)
            | Error::KeyFile(_)
            | Error::InvalidHeader(_)
            | Error::InvalidKdf(_)
            | Error::InvalidEntry(_)
            | Error::InvalidAttachment(_)
            | Error::InvalidBackup(_) => CommandErrorCode::InvalidInput,
            Error::AlreadyExists => CommandErrorCode::AlreadyExists,
            Error::WrongKey => CommandErrorCode::WrongKey,
            Error::NoBackup => CommandErrorCode::NoBackup,
        };
        Self::new(code, error.to_string())
    }
}

impl From<std::io::Error> for CommandError {
    fn from(error: std::io::Error) -> Self {
        Self::new(CommandErrorCode::Io, error.to_string())
    }
}

impl From<serde_json::Error> for CommandError {
    fn from(error: serde_json::Error) -> Self {
        Self::internal(error.to_string())
    }
}

impl From<uuid::Error> for CommandError {
    fn from(error: uuid::Error) -> Self {
        Self::new(
            CommandErrorCode::InvalidUuid,
            format!("uuid invalide : {error}"),
        )
    }
}

/// Une erreur déjà formatée sans type source est traitée comme interne :
/// les validations explicites doivent utiliser `invalid_input`.
impl From<String> for CommandError {
    fn from(message: String) -> Self {
        Self::internal(message)
    }
}

impl From<&str> for CommandError {
    fn from(message: &str) -> Self {
        Self::internal(message)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;
    use crypte_core::Error as CoreError;

    #[test]
    fn serialisation_exacte_du_code_et_de_la_struct() {
        let error = CommandError::invalid_input("format invalide");
        assert_eq!(
            serde_json::to_string(&error).unwrap(),
            r#"{"code":"invalid_input","message":"format invalide"}"#
        );
        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            json!({"code": "invalid_input", "message": "format invalide"})
        );

        let codes = [
            (CommandErrorCode::Locked, "locked"),
            (CommandErrorCode::InvalidInput, "invalid_input"),
            (CommandErrorCode::InvalidUuid, "invalid_uuid"),
            (CommandErrorCode::NotFound, "not_found"),
            (CommandErrorCode::AlreadyExists, "already_exists"),
            (CommandErrorCode::WrongKey, "wrong_key"),
            (CommandErrorCode::NoBackup, "no_backup"),
            (CommandErrorCode::Io, "io"),
            (CommandErrorCode::Internal, "internal"),
        ];
        for (code, expected) in codes {
            assert_eq!(
                serde_json::to_value(code).unwrap(),
                json!(expected),
                "code sérialisé inattendu"
            );
        }
    }

    #[test]
    fn mapping_de_tous_les_variants_de_crypte_core() {
        let cases = vec![
            (
                CoreError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "lecture",
                )),
                CommandErrorCode::Io,
            ),
            (
                CoreError::Kdbx("format KDBX".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::EntryNotFound(Uuid::nil()),
                CommandErrorCode::NotFound,
            ),
            (
                CoreError::GroupNotFound("groupe".into()),
                CommandErrorCode::NotFound,
            ),
            (
                CoreError::InvalidGroupOperation("groupe".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::InvalidPasswordOptions("options".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::InvalidCredentials("credentials".into()),
                CommandErrorCode::InvalidInput,
            ),
            (CoreError::AlreadyExists, CommandErrorCode::AlreadyExists),
            (CoreError::WrongKey, CommandErrorCode::WrongKey),
            (
                CoreError::KeyFile("fichier clé".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::InvalidHeader("en-tête".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::InvalidKdf("KDF".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::InvalidEntry("entrée".into()),
                CommandErrorCode::InvalidInput,
            ),
            (
                CoreError::InvalidAttachment("pièce jointe".into()),
                CommandErrorCode::InvalidInput,
            ),
            (CoreError::NoBackup, CommandErrorCode::NoBackup),
            (
                CoreError::InvalidBackup("sauvegarde".into()),
                CommandErrorCode::InvalidInput,
            ),
        ];

        for (source, expected_code) in cases {
            let expected_message = source.to_string();
            let error = CommandError::from(source);
            assert_eq!(error.code, expected_code);
            assert_eq!(error.message, expected_message);
        }
    }

    #[test]
    fn conversions_des_erreurs_std_serde_uuid_et_textuelles() {
        let source = std::io::Error::new(std::io::ErrorKind::InvalidData, "lecture");
        let expected_message = source.to_string();
        let error = CommandError::from(source);
        assert_eq!(error.code, CommandErrorCode::Io);
        assert_eq!(error.message, expected_message);

        let source = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let expected_message = source.to_string();
        let error = CommandError::from(source);
        assert_eq!(error.code, CommandErrorCode::Internal);
        assert_eq!(error.message, expected_message);

        let source = Uuid::parse_str("invalide").unwrap_err();
        let expected_message = format!("uuid invalide : {source}");
        let error = CommandError::from(source);
        assert_eq!(error.code, CommandErrorCode::InvalidUuid);
        assert_eq!(error.message, expected_message);

        let error = CommandError::from(String::from("défaillance"));
        assert_eq!(error.code, CommandErrorCode::Internal);
        assert_eq!(error.message, "défaillance");

        let error = CommandError::from("défaillance");
        assert_eq!(error.code, CommandErrorCode::Internal);
        assert_eq!(error.message, "défaillance");
    }

    #[test]
    fn with_path_conserve_le_code_et_le_message_du_core() {
        let path = Path::new("/tmp/coffre.kdbx");
        let source = CoreError::WrongKey;
        let expected_message = crypte_core::error::context_path(&source, path);

        let error = CommandError::from(source).with_path(path);

        assert_eq!(error.code, CommandErrorCode::WrongKey);
        assert_eq!(error.message, expected_message);
        assert_eq!(error.to_string(), expected_message);
    }

    #[test]
    fn helpers_et_display_exposent_le_code_et_le_message() {
        let locked = CommandError::locked("coffre non ouvert");
        assert_eq!(locked.code, CommandErrorCode::Locked);
        assert_eq!(locked.message, "coffre non ouvert");

        let invalid = CommandError::invalid_input("entrée invalide");
        assert_eq!(invalid.code, CommandErrorCode::InvalidInput);
        assert_eq!(invalid.message, "entrée invalide");

        let internal = CommandError::internal("configuration indisponible");
        assert_eq!(internal.code, CommandErrorCode::Internal);
        assert_eq!(internal.message, "configuration indisponible");

        let standard_error: &dyn std::error::Error = &locked;
        assert_eq!(standard_error.to_string(), "coffre non ouvert");
    }
}
