// Pure Rust text cleaning & truncation utilities for Wikipedia / Wiktionary lookup.

pub fn truncate(text: &str, max_chars: usize) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut prev_space = true;
    for c in text.chars() {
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
    let clean = collapsed.trim();
    if clean.chars().count() <= max_chars {
        return clean.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    let head: String = clean.chars().take(max_chars - 1).collect();
    let trimmed = if let Some(space) = head.rfind(' ') {
        if space > 0 {
            head[..space].trim_end()
        } else {
            head.trim_end()
        }
    } else {
        head.trim_end()
    };
    format!("{trimmed}…")
}

fn strip_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for c in input.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' && in_tag {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out
}

pub fn plain_snippet(value: &str) -> String {
    let step1 = strip_tags(value);
    let bytes = step1.as_bytes();
    let mut decoded = String::with_capacity(step1.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel_semi) = step1[i + 1..].find(';') {
                if rel_semi > 0 && rel_semi <= 12 {
                    let code = &step1[i + 1..i + 1 + rel_semi];
                    let replacement: Option<String> = if let Some(rest) = code.strip_prefix('#') {
                        let parsed = if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            rest.parse::<u32>().ok()
                        };
                        parsed.map(|pt| {
                            if pt > 0 && pt <= 0x10ffff {
                                char::from_u32(pt).map(|c| c.to_string()).unwrap_or_default()
                            } else {
                                String::new()
                            }
                        })
                    } else {
                        match code.to_ascii_lowercase().as_str() {
                            "amp" => Some("&".to_string()),
                            "quot" => Some("\"".to_string()),
                            "apos" => Some("'".to_string()),
                            "lt" => Some("<".to_string()),
                            "gt" => Some(">".to_string()),
                            "nbsp" => Some(" ".to_string()),
                            _ => None,
                        }
                    };
                    if let Some(rep) = replacement {
                        decoded.push_str(&rep);
                        i += rel_semi + 2;
                        continue;
                    }
                }
            }
        }
        let ch = step1[i..].chars().next().unwrap();
        decoded.push(ch);
        i += ch.len_utf8();
    }
    strip_tags(&decoded)
}
