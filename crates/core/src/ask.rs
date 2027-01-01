//! A question for the assistant on this computer, as it is handed over.

/// So long a question is taken, in characters. The assistant takes no more either.
pub const LONGEST: usize = 2000;

/// One line of plain text, or nothing if there is none in it.
pub fn line(text: &str) -> Option<String> {
    let plain: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let all = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = all.chars().take(LONGEST).collect();
    Some(cut.trim_end().to_string()).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_question_is_one_plain_line_of_bounded_length() {
        assert_eq!(line("  KDV\n nasıl\t\u{7} hesaplanır? ").as_deref(), Some("KDV nasıl hesaplanır?"));
        assert_eq!(line(" \n\0 "), None);
        assert_eq!(line(&"ş".repeat(LONGEST + 50)).unwrap().chars().count(), LONGEST);
    }
}
