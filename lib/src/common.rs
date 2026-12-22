use derive_more::{Deref, Display};

#[derive(Clone, Deref, Debug, Display)]
pub struct CourseCode(String);

impl CourseCode {
    /// Codes are compared in capitals and without surrounding spaces, which a
    /// pasted code easily has.
    pub fn new(code: String) -> CourseCode {
        CourseCode(code.trim().to_uppercase())
    }

    /// Whether the code can be a GraviTrax share code: letters and digits
    /// only, as long as the ones the app hands out. Anything else is not
    /// worth asking Ravensburger about, and must not end up in their URL.
    pub fn is_plausible(&self) -> bool {
        (6..=16).contains(&self.0.len()) && self.0.bytes().all(|b| b.is_ascii_alphanumeric())
    }

    /// Whether the code has the shape of a generated course's label: "MB",
    /// eight characters of a hash in a base32 alphabet without look-alikes,
    /// and the suggestion number 1 to 3. Ravensburger never knows these.
    pub fn is_generated_label(&self) -> bool {
        const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
        let b = self.0.as_bytes();
        b.len() == 11
            && b.starts_with(b"MB")
            && b[2..10].iter().all(|c| ALPHABET.contains(c))
            && (b'1'..=b'3').contains(&b[10])
    }
}

#[cfg(test)]
mod tests {
    use super::CourseCode;

    #[test]
    fn share_codes_are_plausible_and_paths_are_not() {
        assert!(CourseCode::new("q6wrn7x9ou".into()).is_plausible());
        assert!(CourseCode::new("ADVENT21TW08".into()).is_plausible());
        assert!(!CourseCode::new("../x".into()).is_plausible());
        assert!(!CourseCode::new("ABC".into()).is_plausible());
        assert!(!CourseCode::new("Q6WRN7X9OU?x=1".into()).is_plausible());
    }

    #[test]
    fn spaces_around_a_code_do_not_count() {
        assert_eq!(
            CourseCode::new(" z4whfvla9x  ".into()).to_string(),
            "Z4WHFVLA9X"
        );
    }

    #[test]
    fn generated_labels_are_recognised() {
        assert!(CourseCode::new("MBABCDEFGH1".into()).is_generated_label());
        assert!(CourseCode::new("mb23456789".to_string() + "3").is_generated_label());
        assert!(!CourseCode::new("MBABCDEFGH4".into()).is_generated_label());
        assert!(!CourseCode::new("MBABCDEFG1".into()).is_generated_label());
        assert!(!CourseCode::new("MBABCDEFGI1".into()).is_generated_label());
        assert!(!CourseCode::new("Q6WRN7X9OU".into()).is_generated_label());
    }
}
