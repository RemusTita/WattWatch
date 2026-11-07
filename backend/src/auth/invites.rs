// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Registration codes: `WW-XXXX-XXXX-XXXX-XXXX`, 16 Crockford base32
//! characters (80 random bits). Codes are normalised before hashing, so
//! lower case, spaces and the easily confused I, L and O are accepted.
//! Crockford base32: <https://www.crockford.com/base32.html>.

use rand::Rng;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const GROUPS: usize = 4;
const GROUP_LEN: usize = 4;

/// A new code: `(display form, normalised form)`.
pub fn generate_code() -> (String, String) {
    let mut rng = rand::rng();
    let normalised: String = (0..GROUPS * GROUP_LEN)
        .map(|_| ALPHABET[rng.random_range(0..32)] as char)
        .collect();
    (display(&normalised), normalised)
}

fn display(normalised: &str) -> String {
    let groups: Vec<&str> = (0..GROUPS)
        .map(|g| &normalised[g * GROUP_LEN..(g + 1) * GROUP_LEN])
        .collect();
    format!("WW-{}", groups.join("-"))
}

/// Canonical form of user input: upper case, no separators, no `WW` prefix,
/// Crockford substitutions applied.
pub fn normalise(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            other => other,
        })
        .collect();
    match cleaned.strip_prefix("WW") {
        Some(rest) if rest.len() == GROUPS * GROUP_LEN => rest.to_owned(),
        _ => cleaned,
    }
}

/// The part of a code that is safe to show in a list (`WW-3MPA`).
pub fn hint(normalised: &str) -> String {
    format!("WW-{}", &normalised[..GROUP_LEN.min(normalised.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_have_80_bits_in_the_expected_format() {
        let (shown, norm) = generate_code();
        assert_eq!(norm.len(), 16, "16 base32 characters = 80 bits");
        assert_eq!(shown.len(), "WW-XXXX-XXXX-XXXX-XXXX".len());
        assert!(shown.starts_with("WW-"));
        assert_eq!(normalise(&shown), norm);
        assert_ne!(generate_code().1, norm);
    }

    #[test]
    fn normalising_forgives_typing() {
        let norm = "7K4MQ9XD0123ABCD";
        assert_eq!(normalise("ww-7k4m-q9xd-o1i2-3abc"), "7K4MQ9XD01123ABC");
        assert_eq!(normalise("7K4M Q9XD 0123 ABCD"), norm);
        assert_eq!(normalise("WW-7K4M-Q9XD-0123-ABCD"), norm);
        assert_eq!(hint(norm), "WW-7K4M");
    }
}
