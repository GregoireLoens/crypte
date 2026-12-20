//! Générateur de mots de passe (jeu de caractères configurable, échantillonnage
//! par rejet pour éviter les biais modulo).

use rand::Rng;
use secrecy::SecretString;

use crate::error::{Error, Result};

pub const PASSWORD_MIN_LENGTH: usize = 8;
pub const PASSWORD_MAX_LENGTH: usize = 64;

const LOWER_ALL: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const LOWER_SAFE: &[u8] = b"abcdefghijkmnopqrstuvwxyz"; // sans `l` (ambigu avec 1)
const UPPER_ALL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const UPPER_SAFE: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ"; // sans `I`, `O` (ambigus)
const DIGITS_ALL: &[u8] = b"0123456789";
const DIGITS_SAFE: &[u8] = b"23456789"; // sans 0, 1 (ambigus)
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.?";

fn default_avoid_ambiguous() -> bool {
    true
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PasswordOptions {
    pub length: usize,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
    #[serde(default = "default_avoid_ambiguous")]
    pub avoid_ambiguous: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
            avoid_ambiguous: true,
        }
    }
}

impl PasswordOptions {
    fn alphabet(&self) -> Vec<u8> {
        let mut a = Vec::new();
        let (lower, upper, digits) = if self.avoid_ambiguous {
            (LOWER_SAFE, UPPER_SAFE, DIGITS_SAFE)
        } else {
            (LOWER_ALL, UPPER_ALL, DIGITS_ALL)
        };
        if self.lower {
            a.extend_from_slice(lower);
        }
        if self.upper {
            a.extend_from_slice(upper);
        }
        if self.digits {
            a.extend_from_slice(digits);
        }
        if self.symbols {
            a.extend_from_slice(SYMBOLS);
        }
        a
    }
}

/// Génère un mot de passe aléatoire selon `options`.
///
/// Erreur si aucun jeu de caractères n'est activé ou si la longueur sort des
/// bornes 8–64 (les options viennent de l'UI : jamais de panic sur entrée
/// utilisateur).
pub fn generate_password(options: &PasswordOptions) -> Result<SecretString> {
    if !(PASSWORD_MIN_LENGTH..=PASSWORD_MAX_LENGTH).contains(&options.length) {
        return Err(Error::InvalidPasswordOptions(format!(
            "longueur doit être comprise entre {PASSWORD_MIN_LENGTH} et {PASSWORD_MAX_LENGTH}"
        )));
    }
    let alphabet = options.alphabet();
    if alphabet.is_empty() {
        return Err(Error::InvalidPasswordOptions(
            "au moins un jeu de caractères doit être activé".into(),
        ));
    }

    let mut rng = rand::rng();
    let mut out = Vec::with_capacity(options.length);
    // Borne pour l'échantillonnage par rejet : on n'accepte que les byte
    // strictement inférieurs à la plus grande multiple de `len` ≤ 256.
    let max: u16 = 256 - (256 % alphabet.len() as u16);

    while out.len() < options.length {
        let byte = rng.random::<u8>();
        if u16::from(byte) < max {
            out.push(alphabet[(byte as usize) % alphabet.len()]);
        }
    }

    // Mélange final (Fisher-Yates) : l'ordre de génération n'implique pas
    // d'ordre dans le résultat, mais on évite tout biais structurel.
    for i in (1..out.len()).rev() {
        let j = rng.random_range(0..=i);
        out.swap(i, j);
    }

    let s: String = out.iter().map(|&b| b as char).collect();
    Ok(SecretString::from(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

    #[test]
    fn default_length() {
        let pw = generate_password(&PasswordOptions::default()).unwrap();
        assert_eq!(pw.expose_secret().len(), 20);
    }

    #[test]
    fn respects_charset() {
        let opts = PasswordOptions {
            length: 64,
            lower: true,
            upper: false,
            digits: false,
            symbols: false,
            ..Default::default()
        };
        let pw = generate_password(&opts).unwrap();
        assert!(pw
            .expose_secret()
            .chars()
            .all(|c| LOWER_SAFE.contains(&(c as u8))));
    }

    #[test]
    fn ambiguous_chars_excluded() {
        let pw = generate_password(&PasswordOptions::default()).unwrap();
        assert!(!pw.expose_secret().contains(['l', 'I', 'O', '0', '1']));
    }

    #[test]
    fn ambiguous_chars_allowed_when_configured() {
        let opts = PasswordOptions {
            avoid_ambiguous: false,
            ..Default::default()
        };
        let alphabet = opts.alphabet();
        assert!(alphabet.contains(&b'l'));
        assert!(alphabet.contains(&b'I'));
        assert!(alphabet.contains(&b'O'));
        assert!(alphabet.contains(&b'0'));
        assert!(alphabet.contains(&b'1'));
    }

    #[test]
    fn only_digits() {
        let opts = PasswordOptions {
            length: 16,
            lower: false,
            upper: false,
            digits: true,
            symbols: false,
            ..Default::default()
        };
        let pw = generate_password(&opts).unwrap();
        assert!(pw.expose_secret().chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn length_bounds_are_8_and_64() {
        assert_eq!((PASSWORD_MIN_LENGTH, PASSWORD_MAX_LENGTH), (8, 64));
        for length in [8, 64] {
            let opts = PasswordOptions {
                length,
                ..Default::default()
            };
            let pw = generate_password(&opts).unwrap();
            assert_eq!(pw.expose_secret().len(), length);
        }

        for length in [7, 65] {
            let opts = PasswordOptions {
                length,
                ..Default::default()
            };
            assert!(matches!(
                generate_password(&opts),
                Err(Error::InvalidPasswordOptions(_))
            ));
        }
    }

    #[test]
    fn zero_length_is_an_error_not_a_panic() {
        let opts = PasswordOptions {
            length: 0,
            ..Default::default()
        };
        assert!(matches!(
            generate_password(&opts),
            Err(Error::InvalidPasswordOptions(_))
        ));
    }

    #[test]
    fn no_charset_is_an_error_not_a_panic() {
        let opts = PasswordOptions {
            lower: false,
            upper: false,
            digits: false,
            symbols: false,
            ..Default::default()
        };
        assert!(matches!(
            generate_password(&opts),
            Err(Error::InvalidPasswordOptions(_))
        ));
    }
}
