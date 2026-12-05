use derive_more::{Deref, Display};

#[derive(Clone, Deref, Debug, Display)]
pub struct CourseCode(String);

impl CourseCode {
    pub fn new(code: String) -> CourseCode {
        CourseCode(code.to_uppercase())
    }

    /// Whether the code can be a GraviTrax share code: letters and digits
    /// only, as long as the ones the app hands out. Anything else is not
    /// worth asking Ravensburger about, and must not end up in their URL.
    pub fn is_plausible(&self) -> bool {
        (6..=16).contains(&self.0.len()) && self.0.bytes().all(|b| b.is_ascii_alphanumeric())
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
}
