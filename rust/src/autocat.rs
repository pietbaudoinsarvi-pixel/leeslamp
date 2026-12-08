// Pure Rust automatic book categorization (normalization, noise rejection, NL/EN keyword groups).
// Mirrors autocat.js semantics with zero external crates.

use crate::dedupe::normalize_identity;

fn is_trailing_punct_or_space(c: char) -> bool {
    c.is_whitespace() || c.is_ascii_punctuation() || matches!(c, '·' | '•' | '…' | '–' | '—' | '«' | '»' | '“' | '”' | '‘' | '’')
}

pub fn normalize_category(value: &str) -> String {
    let mut collapsed = String::with_capacity(value.len());
    let mut prev_space = true;
    for c in value.chars() {
        if c.is_whitespace() {
            if !prev_space {
                collapsed.push(' ');
                prev_space = true;
            }
        } else {
            collapsed.push(c);
            prev_space = false;
        }
    }
    let trimmed = collapsed.trim_end_matches(is_trailing_punct_or_space).trim();
    if trimmed.is_empty() || trimmed.chars().count() > 200 || !trimmed.chars().any(|c| c.is_alphabetic()) {
        return String::new();
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap();
    let mut out = String::with_capacity(trimmed.len() + 2);
    for uc in first.to_uppercase() {
        out.push(uc);
    }
    out.push_str(chars.as_str());
    out
}

fn is_bisac_code(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 9
        && bytes[0..3].iter().all(|b| b.is_ascii_alphabetic())
        && bytes[3..9].iter().all(|b| b.is_ascii_digit())
}

pub fn usable(value: &str) -> bool {
    if value.is_empty() || value.chars().count() > 40 || value.contains(':') || !value.chars().any(|c| c.is_alphabetic()) {
        return false;
    }
    if is_bisac_code(value) {
        return false;
    }
    let low = value.to_lowercase();
    !matches!(
        low.as_str(),
        "unknown" | "onbekend" | "none" | "n/a" | "general" | "algemeen" | "unspecified" | "other" | "overig"
    )
}

const GROUPS: &[&[&str]] = &[
    &["fiction", "literary", "literature", "novel", "roman", "fictie", "poetry", "poezie", "fantasy", "thriller", "detective"],
    &["business", "management", "leadership", "ondernemen", "ondernemerschap", "leiderschap"],
    &["psychology", "psychologie", "gedrag", "behavior", "behaviour"],
    &["history", "philosophy", "geschiedenis", "filosofie", "maatschappij", "society"],
    &["science", "nature", "technology", "wetenschap", "natuur", "techniek", "scientific"],
    &["religion", "religious", "spirituality", "bible", "spiritualiteit", "religieuze", "religie", "bijbel"],
    &["self help", "personal development", "persoonlijke ontwikkeling", "zelfhulp"],
    &["marketing", "branding", "sales", "verkoop"],
    &["music", "muziek"],
    &["art", "arts", "kunst", "creativity", "creativiteit"],
    &["biography", "memoir", "biografie", "biografieen", "autobiography"],
    &["reference", "encyclopedia", "encyclopedie", "naslag"],
    &["architecture", "geometry", "architectuur", "geometrie", "meetkunde"],
];

fn keyword_text(value: &str) -> String {
    normalize_identity(&value.replace(['_', '-'], " "))
}

fn contains_word_boundary(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || haystack[..abs].chars().next_back().map(|c| !c.is_alphabetic()).unwrap_or(true);
        let after = abs + needle.len();
        let after_ok = after >= haystack.len()
            || haystack[after..].chars().next().map(|c| !c.is_alphabetic()).unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
        while start < haystack.len() && !haystack.is_char_boundary(start) {
            start += 1;
        }
    }
    false
}

/// Wire protocol:
/// Line 0: raw unsplit subjects separated by \t
/// Line 1: split subjects separated by \t
/// Line 2: existing categories separated by \t
pub fn auto_category_wire(input: &str) -> String {
    let mut lines = input.split('\n');
    let raw_line = lines.next().unwrap_or("");
    let split_line = lines.next().unwrap_or("");
    let existing_line = lines.next().unwrap_or("");

    let existing: Vec<&str> = existing_line
        .split('\t')
        .filter(|s| !s.trim().is_empty())
        .collect();
    let existing_norm: Vec<String> = existing.iter().map(|c| normalize_identity(c)).collect();
    let existing_kw: Vec<String> = existing.iter().map(|c| keyword_text(c)).collect();

    let raw_subjects: Vec<String> = raw_line
        .split('\t')
        .map(normalize_category)
        .filter(|s| usable(s))
        .collect();
    let subjects: Vec<String> = split_line
        .split('\t')
        .map(normalize_category)
        .filter(|s| usable(s))
        .collect();

    // 1. Exact category name match (unsplit first, then split)
    for subject in raw_subjects.iter().chain(subjects.iter()) {
        let norm = normalize_identity(subject);
        if let Some(pos) = existing_norm.iter().position(|e| e == &norm) {
            return existing[pos].to_string();
        }
    }

    // 2. Bilingual keyword group match (prefer category containing the matched keyword)
    for subject in &subjects {
        let kw_subj = keyword_text(subject);
        for group in GROUPS {
            if let Some(&hit) = group.iter().find(|&&word| contains_word_boundary(&kw_subj, word)) {
                if let Some(pos) = existing_kw.iter().position(|c| c.contains(hit)) {
                    return existing[pos].to_string();
                }
                if let Some(pos) = existing_kw.iter().position(|c| group.iter().any(|&w| c.contains(w))) {
                    return existing[pos].to_string();
                }
            }
        }
    }

    subjects.into_iter().next().unwrap_or_default()
}
