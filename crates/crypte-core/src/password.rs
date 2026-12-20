//! Évaluation locale et déterministe de la robustesse d'un mot de passe.
//!
//! Cette estimation heuristique reste volontairement simple : elle ne constitue
//! pas une mesure cryptographique et ne remplace pas un générateur aléatoire.

use std::collections::HashSet;

use serde::Serialize;

/// Résultat sérialisable partagé par l'audit, les commandes Tauri et l'UI.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PasswordStrength {
    /// Score de 0 (vide) à 4 (fort).
    pub score: u8,
    /// Estimation d'entropie en bits, après pénalités éventuelles.
    pub bits: f64,
}

fn score_from_bits(bits: f64) -> u8 {
    if bits < 40.0 {
        1
    } else if bits < 60.0 {
        2
    } else if bits < 80.0 {
        3
    } else {
        4
    }
}

/// Estime la force d'un mot de passe localement.
///
/// Le calcul historique est conservé à l'identique : longueur en caractères
/// Unicode × log2(taille de l'alphabet), pénalités de diversité et petite liste
/// locale de mots de passe courants. Aucun secret n'est journalisé.
pub fn password_strength(password: &str) -> PasswordStrength {
    let len = password.chars().count();
    if len == 0 {
        return PasswordStrength {
            score: 0,
            bits: 0.0,
        };
    }

    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password
        .chars()
        .any(|c| !c.is_ascii_alphanumeric() && !c.is_whitespace());
    let mut pool = 0u32;
    if has_lower {
        pool += 26;
    }
    if has_upper {
        pool += 26;
    }
    if has_digit {
        pool += 10;
    }
    if has_symbol {
        pool += 33;
    }
    if pool == 0 {
        pool = 95;
    }

    let mut bits = len as f64 * f64::from(pool).log2();
    let unique = password.chars().collect::<HashSet<_>>().len();
    if unique <= 2 {
        bits *= 0.4;
    } else if unique <= 4 {
        bits *= 0.7;
    }

    const COMMON: &[&str] = &[
        "password",
        "123456",
        "12345678",
        "123456789",
        "qwerty",
        "azerty",
        "motdepasse",
        "admin",
        "letmein",
        "welcome",
        "abc123",
        "password1",
        "111111",
        "000000",
    ];
    let lower = password.to_ascii_lowercase();
    if COMMON.iter().any(|common| lower == *common) {
        bits = bits.min(20.0);
    }

    PasswordStrength {
        score: score_from_bits(bits),
        bits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_password_has_a_zero_score() {
        assert_eq!(
            password_strength(""),
            PasswordStrength {
                score: 0,
                bits: 0.0
            }
        );
    }

    #[test]
    fn repeated_a_keeps_its_historical_score_and_bits() {
        let strength = password_strength(&"a".repeat(20));
        assert_eq!(strength.score, 1);
        assert!((strength.bits - 37.603_517_745_128_734).abs() < 1e-10);
    }

    #[test]
    fn common_passwords_remain_weak_regardless_of_case() {
        for password in [
            "password",
            "PASSWORD",
            "123456",
            "12345678",
            "123456789",
            "qwerty",
            "azerty",
            "motdepasse",
            "admin",
            "letmein",
            "welcome",
            "abc123",
            "password1",
            "111111",
            "000000",
        ] {
            let strength = password_strength(password);
            assert_eq!(strength.score, 1, "mot courant accepté : {password}");
            assert!(strength.bits <= 20.0, "bits excessifs pour : {password}");
        }
    }

    #[test]
    fn score_thresholds_are_unchanged() {
        assert_eq!(score_from_bits(39.999_999), 1);
        assert_eq!(score_from_bits(40.0), 2);
        assert_eq!(score_from_bits(59.999_999), 2);
        assert_eq!(score_from_bits(60.0), 3);
        assert_eq!(score_from_bits(79.999_999), 3);
        assert_eq!(score_from_bits(80.0), 4);
    }

    #[test]
    fn diversity_penalties_are_unchanged() {
        let four_unique = password_strength(&"abcd".repeat(5));
        assert_eq!(four_unique.score, 3);
        assert!((four_unique.bits - 65.806_156_053_975_27).abs() < 1e-10);

        let five_unique = password_strength(&"abcde".repeat(4));
        assert_eq!(five_unique.score, 4);
        assert!((five_unique.bits - 94.008_794_362_821_83).abs() < 1e-10);
    }

    #[test]
    fn unicode_is_counted_in_characters_not_utf8_bytes() {
        let accented = password_strength(&"é".repeat(20));
        assert_eq!(accented.score, 2);
        assert!((accented.bits - 40.355_152_954_867_634).abs() < 1e-10);
        assert_eq!(accented, password_strength(&"🔐".repeat(20)));
    }

    #[test]
    fn serialized_result_contains_only_score_and_bits() {
        let password = "a".repeat(20);
        let value = serde_json::to_value(password_strength(&password)).unwrap();
        let object = value.as_object().unwrap();
        assert_eq!(object.len(), 2);
        assert_eq!(value["score"], 1);
        assert!(value["bits"].is_number());
        assert!(!value.to_string().contains(&password));
    }
}
