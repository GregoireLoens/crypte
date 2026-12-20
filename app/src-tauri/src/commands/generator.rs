use secrecy::ExposeSecret;

use crypte_core::generator::{generate_password, PasswordOptions};
use crypte_core::password::{password_strength as core_password_strength, PasswordStrength};

use crate::error::CommandError;

use super::CmdResult;

/// Génère un mot de passe. Le retour est une `String` simple : l'UI l'envoie
/// au presse-papiers (auto-effacement géré côté frontend).
#[tauri::command]
pub(crate) fn generate(options: PasswordOptions) -> CmdResult<String> {
    let pw = generate_password(&options).map_err(CommandError::from)?;
    Ok(pw.expose_secret().to_string())
}

/// Évalue un secret sans le journaliser ; `SecretString` est zéroïsé à sa chute.
#[tauri::command]
pub(crate) fn password_strength(password: String) -> CmdResult<PasswordStrength> {
    let password = secrecy::SecretString::from(password);
    Ok(core_password_strength(password.expose_secret()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strength_command_matches_the_core() {
        let strength = password_strength("a".repeat(20)).expect("évaluation locale");
        assert_eq!(strength, core_password_strength(&"a".repeat(20)));
        assert_eq!(strength.score, 1);
    }
}
