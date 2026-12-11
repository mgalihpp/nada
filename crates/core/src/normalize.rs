use unicode_normalization::UnicodeNormalization;

/// Key that keeps "Kala Biru", "kala  biru" and "Kalá Biru" as one artist.
pub fn name_key(name: &str) -> String {
    let folded: String = name
        .nfkd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn slug(name: &str) -> String {
    let key = name_key(name);
    let mut out = String::with_capacity(key.len());
    for c in key.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_end_matches('-').to_string();
    if trimmed.is_empty() { "artis".into() } else { trimmed }
}

/// Trims and collapses inner whitespace of user text fields.
pub fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(clean).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_case_space_and_accents() {
        assert_eq!(name_key("  Kalá   Biru "), "kala biru");
        assert_eq!(name_key("KALA BIRU"), name_key("kala biru"));
        assert_eq!(slug("Sora & Senandika"), "sora-senandika");
    }
}
