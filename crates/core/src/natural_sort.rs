use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq)]
enum SortToken {
    Word(String),
    Num { trimmed: String, raw_len: usize },
}

fn normalize_digit(c: char) -> Option<char> {
    match c {
        '0'..='9' => Some(c),
        '٠'..='٩' => Some(char::from(b'0' + (c as u32 - '٠' as u32) as u8)),
        '۰'..='۹' => Some(char::from(b'0' + (c as u32 - '۰' as u32) as u8)),
        _ => None,
    }
}

fn is_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '-' | '_' | '.' | '[' | ']' | '(' | ')' | '{' | '}' | ':' | ';' | ',' | '–' | '—' | '/' | '\\'
        )
}

fn tokenize(s: &str) -> Vec<SortToken> {
    let mut tokens = Vec::new();
    let mut chars = s.chars().peekable();

    while let Some(&c) = chars.peek() {
        if is_separator(c) {
            chars.next();
            continue;
        }
        if normalize_digit(c).is_some() {
            let mut raw = String::new();
            while let Some(&nc) = chars.peek() {
                if let Some(d) = normalize_digit(nc) {
                    raw.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            let trimmed = raw.trim_start_matches('0').to_string();
            tokens.push(SortToken::Num {
                trimmed,
                raw_len: raw.len(),
            });
        } else {
            let mut word = String::new();
            while let Some(&wc) = chars.peek() {
                if is_separator(wc) || normalize_digit(wc).is_some() {
                    break;
                }
                for lc in wc.to_lowercase() {
                    word.push(lc);
                }
                chars.next();
            }
            if !word.is_empty() {
                tokens.push(SortToken::Word(word));
            }
        }
    }

    tokens
}

fn is_chapter_synonym(w: &str) -> bool {
    matches!(
        w,
        "ch" | "chap" | "chapter" | "c" | "ep" | "episode" | "part" | "pt" | "الفصل" | "فصل" | "شابتر"
    )
}

fn is_volume_synonym(w: &str) -> bool {
    matches!(
        w,
        "vol" | "volume" | "v" | "tome" | "book" | "المجلد" | "مجلد"
    )
}

fn cmp_tokens(ta: &[SortToken], tb: &[SortToken], raw_a: &str, raw_b: &str) -> Ordering {
    for (a, b) in ta.iter().zip(tb.iter()) {
        let ord = match (a, b) {
            (
                SortToken::Num {
                    trimmed: aa,
                    raw_len: la,
                },
                SortToken::Num {
                    trimmed: bb,
                    raw_len: lb,
                },
            ) => aa
                .len()
                .cmp(&bb.len())
                .then_with(|| aa.cmp(bb))
                .then_with(|| la.cmp(lb)),
            (SortToken::Num { .. }, SortToken::Word(_)) => Ordering::Less,
            (SortToken::Word(_), SortToken::Num { .. }) => Ordering::Greater,
            (SortToken::Word(wa), SortToken::Word(wb)) => wa.cmp(wb),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    ta.len().cmp(&tb.len()).then_with(|| raw_a.cmp(raw_b))
}

/// Compares two strings using natural human alphanumeric ordering, normalizing Arabic-Indic /
/// Persian digits and treating mixed punctuation separators consistently.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ta = tokenize(a);
    let tb = tokenize(b);
    cmp_tokens(&ta, &tb, a, b)
}

fn canonicalize_chapter_tokens(tokens: Vec<SortToken>) -> Vec<SortToken> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let next_is_num = matches!(tokens.get(i + 1), Some(SortToken::Num { .. }));
        if let SortToken::Word(w) = &tokens[i] {
            if next_is_num && is_chapter_synonym(w) {
                i += 1;
                continue;
            }
            if next_is_num && is_volume_synonym(w) {
                out.push(SortToken::Word("vol".to_string()));
                i += 1;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

/// Smart manga/chapter comparator that normalizes chapter & volume synonyms in English & Arabic
/// (`Ch-1`, `Chapter 3`, `c04`, `الفصل 6`, `الفصل ١٠`), ignores separator noise (`-`, `_`, `.`,
/// spaces, brackets), and orders volumes/chapters accurately.
pub fn smart_chapter_cmp(a: &str, b: &str) -> Ordering {
    let ta = canonicalize_chapter_tokens(tokenize(a));
    let tb = canonicalize_chapter_tokens(tokenize(b));
    cmp_tokens(&ta, &tb, a, b)
}

/// Formats a normalized integer token without leading zeros (keeping `"0"` for zero).
fn fmt_num_token(trimmed: &str) -> &str {
    if trimmed.is_empty() {
        "0"
    } else {
        trimmed
    }
}

/// Extracts a concise chapter/volume display badge from a filename/title (preserving `.5`
/// fractional chapters when separated by a dot).
pub fn extract_chapter_badge(title: &str, fallback_one_based: usize) -> String {
    let mut chars = title.chars().peekable();
    let mut parts: Vec<(String, String, bool)> = Vec::new(); // (prev_word, num_str, preceded_by_dot)
    let mut last_word = String::new();
    let mut last_sep_was_dot = false;

    while let Some(&c) = chars.peek() {
        if is_separator(c) {
            if c == '.' {
                last_sep_was_dot = true;
            } else if !c.is_whitespace() {
                last_sep_was_dot = false;
            }
            chars.next();
            continue;
        }
        if normalize_digit(c).is_some() {
            let mut raw = String::new();
            while let Some(&nc) = chars.peek() {
                if let Some(d) = normalize_digit(nc) {
                    raw.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            let num = fmt_num_token(raw.trim_start_matches('0')).to_string();
            // Merge decimal chapter suffix like `10.5`
            if last_sep_was_dot && !parts.is_empty() && last_word.is_empty() {
                if let Some(prev) = parts.last_mut() {
                    if !prev.1.contains('.') {
                        prev.1.push('.');
                        prev.1.push_str(&raw);
                        last_sep_was_dot = false;
                        continue;
                    }
                }
            }
            parts.push((std::mem::take(&mut last_word), num, last_sep_was_dot));
            last_sep_was_dot = false;
        } else {
            let mut word = String::new();
            while let Some(&wc) = chars.peek() {
                if is_separator(wc) || normalize_digit(wc).is_some() {
                    break;
                }
                for lc in wc.to_lowercase() {
                    word.push(lc);
                }
                chars.next();
            }
            last_word = word;
            last_sep_was_dot = false;
        }
    }

    let mut vol_num: Option<String> = None;
    let mut ch_num: Option<String> = None;
    let mut last_plain_num: Option<String> = None;

    for (pw, num, _) in &parts {
        if is_volume_synonym(pw) {
            vol_num = Some(num.clone());
        } else if is_chapter_synonym(pw) {
            ch_num = Some(num.clone());
        } else {
            last_plain_num = Some(num.clone());
        }
    }

    match (vol_num, ch_num, last_plain_num) {
        (Some(v), Some(c), _) => format!("V{} · {}", v, c),
        (Some(v), None, Some(c)) => format!("V{} · {}", v, c),
        (Some(v), None, None) => format!("Vol {}", v),
        (None, Some(c), _) => format!("#{}", c),
        (None, None, Some(n)) => format!("#{}", n),
        (None, None, None) => format!("#{}", fallback_one_based),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_natural_sort_pages() {
        let mut pages = vec!["10.jpg", "2.jpg", "1.jpg", "002.jpg", "20.jpg"];
        pages.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(pages, vec!["1.jpg", "2.jpg", "002.jpg", "10.jpg", "20.jpg"]);
    }

    #[test]
    fn test_smart_chapter_sort_mixed_separators_arabic_and_decimals() {
        let mut chapters = vec![
            "Ch 11",
            "الفصل ١٠",
            "Ch-1",
            "Chapter 3",
            "Ch_2",
            "05",
            "c04",
            "الفصل 6",
            "Ch 10.5",
        ];
        chapters.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(
            chapters,
            vec![
                "Ch-1",
                "Ch_2",
                "Chapter 3",
                "c04",
                "05",
                "الفصل 6",
                "الفصل ١٠",
                "Ch 10.5",
                "Ch 11",
            ]
        );
    }

    #[test]
    fn test_smart_chapter_sort_volumes() {
        let mut vols = vec!["Volume 10", "v03", "Vol-2", "المجلد 4", "Vol 1"];
        vols.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(vols, vec!["Vol 1", "Vol-2", "v03", "المجلد 4", "Volume 10"]);

        let mut vc = vec!["Vol 2 Ch 1", "Vol 1 Ch 10", "Vol 1 Ch 2"];
        vc.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(vc, vec!["Vol 1 Ch 2", "Vol 1 Ch 10", "Vol 2 Ch 1"]);
    }

    #[test]
    fn test_extract_chapter_badge() {
        assert_eq!(extract_chapter_badge("الفصل 34", 1), "#34");
        assert_eq!(extract_chapter_badge("الفصل ١٢", 1), "#12");
        assert_eq!(extract_chapter_badge("Ch-10.5", 1), "#10.5");
        assert_eq!(extract_chapter_badge("Pandora Hearts - 005", 1), "#5");
        assert_eq!(extract_chapter_badge("Vol 2 Ch 10.5", 1), "V2 · 10.5");
        assert_eq!(extract_chapter_badge("المجلد 3", 1), "Vol 3");
        assert_eq!(extract_chapter_badge("Prologue", 7), "#7");
    }
}
