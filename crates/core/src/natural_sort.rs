use std::cmp::Ordering;

/// Total-ordered finite float wrapper for deterministic, strictly transitive sorting.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OrdF64(f64);

impl Eq for OrdF64 {}

impl PartialOrd for OrdF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrdF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RawToken {
    Word(String),
    Num {
        value_bits: u64,
        raw: String,
    },
}

impl RawToken {
    fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Num { value_bits, .. } => Some(f64::from_bits(*value_bits)),
            Self::Word(_) => None,
        }
    }
}

fn normalize_digit(c: char) -> Option<char> {
    match c {
        '0'..='9' => Some(c),
        '٠'..='٩' => Some(char::from(b'0' + (c as u32 - '٠' as u32) as u8)),
        '۰'..='۹' => Some(char::from(b'0' + (c as u32 - '۰' as u32) as u8)),
        _ => None,
    }
}

fn is_arabic_diacritic_or_tatweel(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}')
}

fn normalize_arabic_char(c: char) -> char {
    match c {
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ة' => 'ه',
        'ى' => 'ي',
        other => other,
    }
}

fn is_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '-' | '_'
                | '.'
                | '['
                | ']'
                | '('
                | ')'
                | '{'
                | '}'
                | ':'
                | ';'
                | ','
                | '–'
                | '—'
                | '/'
                | '\\'
                | '|'
                | '+'
                | '،'
                | '؛'
        )
}

const GLUED_ARABIC_PREFIXES: &[&str] = &[
    "المجلد", "مجلد", "الفصل", "فصل", "السنه", "سنه", "الموسم", "موسم", "الجزء", "جزء",
    "الكتاب", "كتاب", "الارك", "ارك",
];

fn split_glued_arabic_word(word: &str, out: &mut Vec<RawToken>) {
    for &prefix in GLUED_ARABIC_PREFIXES {
        if let Some(rest) = word.strip_prefix(prefix) {
            // Only split if the remaining suffix looks like a meaningful word (e.g. الثاني, الاول)
            if rest.chars().count() >= 3 {
                out.push(RawToken::Word(prefix.to_string()));
                split_glued_arabic_word(rest, out);
                return;
            }
        }
    }
    out.push(RawToken::Word(word.to_string()));
}

/// Tokenizes filenames into normalized lowercase words (with Arabic normalization and
/// glued-prefix splitting) and real decimal numbers (`11.5`, `11.75`, `10.25`, `٠٥`, etc.).
fn tokenize(s: &str) -> Vec<RawToken> {
    let mut tokens = Vec::new();
    let mut chars = s.chars().peekable();

    while let Some(&c) = chars.peek() {
        if is_arabic_diacritic_or_tatweel(c) {
            chars.next();
            continue;
        }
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
            // Check for decimal fraction `.5`, `.25`, `.75` directly between digits
            if chars.peek() == Some(&'.') {
                let mut lookahead = chars.clone();
                lookahead.next(); // skip '.'
                if lookahead.peek().and_then(|&d| normalize_digit(d)).is_some() {
                    chars.next(); // consume '.'
                    raw.push('.');
                    while let Some(&nc) = chars.peek() {
                        if let Some(d) = normalize_digit(nc) {
                            raw.push(d);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                }
            }
            let val = raw.parse::<f64>().unwrap_or(0.0);
            tokens.push(RawToken::Num {
                value_bits: val.to_bits(),
                raw,
            });
        } else {
            let mut word = String::new();
            while let Some(&wc) = chars.peek() {
                if is_arabic_diacritic_or_tatweel(wc) {
                    chars.next();
                    continue;
                }
                if is_separator(wc) || normalize_digit(wc).is_some() {
                    break;
                }
                let nw = normalize_arabic_char(wc);
                for lc in nw.to_lowercase() {
                    word.push(lc);
                }
                chars.next();
            }
            if !word.is_empty() {
                split_glued_arabic_word(&word, &mut tokens);
            }
        }
    }

    tokens
}

fn is_year_synonym(w: &str) -> bool {
    matches!(
        w,
        "year" | "yr" | "season" | "s" | "السنه" | "سنه" | "الموسم" | "موسم" | "الارك" | "ارك" | "arc"
    )
}

fn is_volume_synonym(w: &str) -> bool {
    matches!(
        w,
        "vol"
            | "volume"
            | "v"
            | "tome"
            | "book"
            | "المجلد"
            | "مجلد"
            | "الجزء"
            | "جزء"
            | "الكتاب"
            | "كتاب"
    )
}

fn is_chapter_synonym(w: &str) -> bool {
    matches!(
        w,
        "ch" | "chap"
            | "chapter"
            | "c"
            | "ep"
            | "episode"
            | "part"
            | "pt"
            | "الفصل"
            | "فصل"
            | "شابتر"
            | "البارت"
            | "بارت"
    )
}

fn is_side_story_synonym(w: &str) -> bool {
    matches!(
        w,
        "ss" | "side"
            | "sidestory"
            | "extra"
            | "extras"
            | "bonus"
            | "omake"
            | "special"
            | "short"
            | "shortstories"
            | "جانبي"
            | "جانبيه"
            | "الجانبي"
            | "الجانبيه"
            | "القصص"
            | "قصص"
            | "اضافي"
            | "اضافيه"
            | "ملحق"
    )
}

fn is_prologue_synonym(w: &str) -> bool {
    matches!(w, "prologue" | "intro" | "مقدمه" | "المقدمه" | "تمهيد")
}

fn is_epilogue_synonym(w: &str) -> bool {
    matches!(w, "epilogue" | "afterword" | "خاتمه" | "الخاتمه")
}

fn parse_unit_word(w: &str) -> Option<f64> {
    match w {
        "zero" | "صفر" | "الصفر" => Some(0.0),
        "first" | "one" | "اول" | "الاول" | "الاولي" | "اولي" | "واحد" | "واحده" | "احد"
        | "احدي" | "حادي" | "حاديه" | "الحادي" | "الحاديه" => Some(1.0),
        "second" | "two" | "ثاني" | "الثاني" | "ثانيه" | "الثانيه" | "اثنان" | "اثنين" => Some(2.0),
        "third" | "three" | "ثالث" | "الثالث" | "ثالثه" | "الثالثه" | "ثلاث" | "ثلاثه" => Some(3.0),
        "fourth" | "four" | "رابع" | "الرابع" | "رابعه" | "الرابعه" | "اربع" | "اربعه" => Some(4.0),
        "fifth" | "five" | "خامس" | "الخامس" | "خامسه" | "الخامسه" | "خمس" | "خمسه" => Some(5.0),
        "sixth" | "six" | "سادس" | "السادس" | "سادسه" | "السادسه" | "ست" | "سته" => Some(6.0),
        "seventh" | "seven" | "سابع" | "السابع" | "سابعه" | "السابعه" | "سبع" | "سبعه" => Some(7.0),
        "eighth" | "eight" | "ثامن" | "الثامن" | "ثامنه" | "الثامنه" | "ثمان" | "ثمانيه" => Some(8.0),
        "ninth" | "nine" | "تاسع" | "التاسع" | "تاسعه" | "التاسعه" | "تسع" | "تسعه" => Some(9.0),
        "tenth" | "ten" | "عاشر" | "العاشر" | "عاشره" | "العاشره" | "عشر" | "عشره" => Some(10.0),
        "eleventh" | "eleven" => Some(11.0),
        "twelfth" | "twelve" => Some(12.0),
        "thirteenth" | "thirteen" => Some(13.0),
        "fourteenth" | "fourteen" => Some(14.0),
        "fifteenth" | "fifteen" => Some(15.0),
        _ => None,
    }
}

fn parse_tens_word(w: &str) -> Option<f64> {
    match w {
        "عشرون" | "عشرين" | "العشرون" | "العشرين" | "twenty" => Some(20.0),
        "ثلاثون" | "ثلاثين" | "الثلاثون" | "الثلاثين" | "thirty" => Some(30.0),
        "اربعون" | "اربعين" | "الاربعون" | "الاربعين" | "forty" => Some(40.0),
        "خمسون" | "خمسين" | "الخمسون" | "الخمسين" | "fifty" => Some(50.0),
        "ستون" | "ستين" | "الستون" | "الستين" | "sixty" => Some(60.0),
        "سبعون" | "سبعين" | "السبعون" | "السبعين" | "seventy" => Some(70.0),
        "ثمانون" | "ثمانين" | "الثمانون" | "الثمانين" | "eighty" => Some(80.0),
        "تسعون" | "تسعين" | "التسعون" | "التسعين" | "ninety" => Some(90.0),
        _ => None,
    }
}

fn is_half_word(w: &str) -> bool {
    matches!(w, "ونصف" | "والنصف" | "نصف" | "النصف" | "half")
}

/// Parses a number starting at `tokens[idx]`, returning `(value, tokens_consumed)`.
/// Supports decimals (`11.5`, `11.75`), Arabic/English ordinals (`التاسع`, `الثالثه`),
/// teens (`الحادي عشر`), compound tens (`الحادي والعشرون`), and `.5` suffixes (`ونصف`).
fn parse_number_at(tokens: &[RawToken], idx: usize) -> Option<(f64, usize)> {
    let tok = tokens.get(idx)?;
    if let Some(v) = tok.as_f64() {
        let mut val = v;
        let mut consumed = 1;
        if let Some(RawToken::Word(nw)) = tokens.get(idx + 1) {
            if is_half_word(nw) {
                val += 0.5;
                consumed += 1;
            }
        }
        return Some((val, consumed));
    }

    let RawToken::Word(w) = tok else {
        return None;
    };

    if let Some(tens) = parse_tens_word(w) {
        return Some((tens, 1));
    }

    let unit = parse_unit_word(w)?;
    let mut val = unit;
    let mut consumed = 1;

    // Arabic teens: e.g. `الحادي عشر` (11), `الثاني عشر` (12) .. `التاسع عشر` (19)
    if (1.0..=9.0).contains(&unit) {
        if let Some(RawToken::Word(nw)) = tokens.get(idx + 1) {
            if matches!(nw.as_str(), "عشر" | "عشره") {
                val = 10.0 + unit;
                consumed = 2;
            } else if nw == "و" {
                if let Some(RawToken::Word(tw)) = tokens.get(idx + 2) {
                    if let Some(tens) = parse_tens_word(tw) {
                        val = tens + unit;
                        consumed = 3;
                    } else if is_half_word(tw) {
                        val += 0.5;
                        consumed = 3;
                    }
                }
            } else if let Some(tw_stripped) = nw.strip_prefix('و') {
                if let Some(tens) = parse_tens_word(tw_stripped) {
                    val = tens + unit;
                    consumed = 2;
                } else if is_half_word(nw) {
                    val += 0.5;
                    consumed = 2;
                }
            }
        }
    } else if let Some(RawToken::Word(nw)) = tokens.get(idx + consumed) {
        if is_half_word(nw) {
            val += 0.5;
            consumed += 1;
        }
    }

    Some((val, consumed))
}

#[derive(Debug, Clone)]
struct ParsedSemanticInfo {
    year_num: Option<f64>,
    vol_num: Option<f64>,
    vol_range_end: Option<f64>,
    ch_num: Option<f64>,
    first_plain_num: Option<f64>,
    has_side_story: bool,
    has_prologue: bool,
    has_epilogue: bool,
    tokens: Vec<RawToken>,
}

fn is_site_tag_word(w: &str) -> bool {
    matches!(w, "dl" | "app" | "net" | "com" | "org" | "info" | "xyz")
}

fn is_jp_vol_suffix(w: &str) -> bool {
    w.starts_with('巻')
}

fn is_jp_ch_suffix(w: &str) -> bool {
    w.starts_with('話')
}

fn parse_semantic_info(s: &str) -> ParsedSemanticInfo {
    let tokens = tokenize(s);
    let mut year_num = None;
    let mut vol_num = None;
    let mut vol_range_end = None;
    let mut ch_num = None;
    let mut first_plain_num = None;
    let mut has_side_story = false;
    let mut has_prologue = false;
    let mut has_epilogue = false;

    let mut i = 0;
    while i < tokens.len() {
        if let RawToken::Word(w) = &tokens[i] {
            if is_side_story_synonym(w) {
                has_side_story = true;
                i += 1;
                continue;
            }
            if is_prologue_synonym(w) {
                has_prologue = true;
                i += 1;
                continue;
            }
            if is_epilogue_synonym(w) {
                has_epilogue = true;
                i += 1;
                continue;
            }
            // Japanese prefix `第` followed by number + `巻` (volume) or `話` (chapter), e.g. `第04巻w`
            if w == "第" {
                if let Some((num, consumed)) = parse_number_at(&tokens, i + 1) {
                    if let Some(RawToken::Word(suf)) = tokens.get(i + 1 + consumed) {
                        if is_jp_vol_suffix(suf) {
                            if vol_num.is_none() {
                                vol_num = Some(num);
                            }
                            i += 2 + consumed;
                            continue;
                        }
                        if is_jp_ch_suffix(suf) {
                            if ch_num.is_none() {
                                ch_num = Some(num);
                            }
                            i += 2 + consumed;
                            continue;
                        }
                    }
                }
            }
            if is_year_synonym(w) {
                if let Some((num, consumed)) = parse_number_at(&tokens, i + 1) {
                    if year_num.is_none() {
                        year_num = Some(num);
                    }
                    i += 1 + consumed;
                    continue;
                }
            }
            if is_volume_synonym(w) {
                if let Some((num, consumed)) = parse_number_at(&tokens, i + 1) {
                    if vol_num.is_none() {
                        vol_num = Some(num);
                        // Capture hyphenated volume ranges like `v01-03`, `vol 01-22`, `v05-12`
                        if let Some(RawToken::Num { value_bits, .. }) = tokens.get(i + 1 + consumed) {
                            let end_val = f64::from_bits(*value_bits);
                            if end_val > num && end_val <= 999.0 {
                                vol_range_end = Some(end_val);
                                i += 2 + consumed;
                                continue;
                            }
                        }
                    }
                    i += 1 + consumed;
                    continue;
                }
            }
            if is_chapter_synonym(w) {
                if let Some((num, consumed)) = parse_number_at(&tokens, i + 1) {
                    if ch_num.is_none() {
                        ch_num = Some(num);
                    }
                    i += 1 + consumed;
                    continue;
                }
            }
        }
        if let Some((num, consumed)) = parse_number_at(&tokens, i) {
            // Skip site-tag prefixes like `13DL.APP` (e.g. `13` followed by `dl` / `app` / `net`)
            let is_site_tag = tokens
                .get(i + consumed)
                .and_then(|t| match t {
                    RawToken::Word(w) => Some(is_site_tag_word(w)),
                    _ => None,
                })
                .unwrap_or(false);
            if !is_site_tag {
                // Also handle Japanese `<N>巻` / `<N>話` without leading `第`
                if let Some(RawToken::Word(suf)) = tokens.get(i + consumed) {
                    if is_jp_vol_suffix(suf) && vol_num.is_none() {
                        vol_num = Some(num);
                        i += consumed + 1;
                        continue;
                    }
                    if is_jp_ch_suffix(suf) && ch_num.is_none() {
                        ch_num = Some(num);
                        i += consumed + 1;
                        continue;
                    }
                }
                if first_plain_num.is_none() {
                    first_plain_num = Some(num);
                }
            }
            i += consumed;
            continue;
        }
        i += 1;
    }

    ParsedSemanticInfo {
        year_num,
        vol_num,
        vol_range_end,
        ch_num,
        first_plain_num,
        has_side_story,
        has_prologue,
        has_epilogue,
        tokens,
    }
}

fn cmp_raw_tokens(ta: &[RawToken], tb: &[RawToken], raw_a: &str, raw_b: &str) -> Ordering {
    for (a, b) in ta.iter().zip(tb.iter()) {
        let ord = match (a, b) {
            (RawToken::Num { value_bits: ab, raw: ar }, RawToken::Num { value_bits: bb, raw: br }) => {
                OrdF64(f64::from_bits(*ab))
                    .cmp(&OrdF64(f64::from_bits(*bb)))
                    .then_with(|| ar.len().cmp(&br.len()))
            }
            (RawToken::Num { .. }, RawToken::Word(_)) => Ordering::Less,
            (RawToken::Word(_), RawToken::Num { .. }) => Ordering::Greater,
            (RawToken::Word(wa), RawToken::Word(wb)) => wa.cmp(wb),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    ta.len().cmp(&tb.len()).then_with(|| raw_a.cmp(raw_b))
}

/// Compares two strings using natural human alphanumeric ordering, normalizing Arabic-Indic /
/// Persian digits and real decimals (`10.25`, `11.5`, `11.75`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ta = tokenize(a);
    let tb = tokenize(b);
    cmp_raw_tokens(&ta, &tb, a, b)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SmartSortKey {
    bucket: u8,
    primary: Option<OrdF64>,
    vol_range_end: Option<OrdF64>,
    secondary: Option<OrdF64>,
    side_story_rank: u8,
    year_tiebreak: Option<OrdF64>,
}

fn build_smart_key(info: &ParsedSemanticInfo) -> SmartSortKey {
    let primary = info
        .vol_num
        .or(info.ch_num)
        .or(info.year_num)
        .or(info.first_plain_num);
    let secondary = if info.vol_num.is_some() {
        info.ch_num
    } else {
        None
    };

    let bucket = if primary.is_some() {
        1
    } else if info.has_prologue {
        0
    } else if info.has_side_story {
        2
    } else if info.has_epilogue {
        3
    } else {
        4
    };

    let side_story_rank = if primary.is_some() && info.has_side_story {
        1
    } else {
        0
    };

    SmartSortKey {
        bucket,
        primary: primary.map(OrdF64),
        vol_range_end: info.vol_range_end.map(OrdF64),
        secondary: secondary.map(OrdF64),
        side_story_rank,
        year_tiebreak: info.year_num.map(OrdF64),
    }
}

/// Smart manga & novel comparator that:
/// - Normalizes Arabic diacritics, `أ/إ/آ`, `ة/ه`, `ى/ي`, and glued prefixes (`المجلدالثاني`)
/// - Parses Arabic & English ordinals (`التاسع` -> 9, `الثالثه` -> 3, `الحادي عشر` -> 11)
/// - Parses real decimals (`4.5`, `10.25`, `11.5`, `11.75`)
/// - Places side stories right after their matching volume (`المجلد السابع` < `المجلد السابع---القصص الجانبية`)
/// - Uses a strictly transitive total-order key across all filenames.
pub fn smart_chapter_cmp(a: &str, b: &str) -> Ordering {
    let ia = parse_semantic_info(a);
    let ib = parse_semantic_info(b);
    let ka = build_smart_key(&ia);
    let kb = build_smart_key(&ib);
    ka.cmp(&kb)
        .then_with(|| cmp_raw_tokens(&ia.tokens, &ib.tokens, a, b))
}

fn format_clean_num(val: f64) -> String {
    if (val - val.round()).abs() < 1e-6 {
        format!("{}", val.round() as i64)
    } else {
        let s = format!("{:.4}", val);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Extracts `(volume_number, chapter_number)` display strings from a title/filename.
/// When a volume number is present without an explicit chapter number, chapter number is `None`
/// so volumes aren't mislabeled as chapters when filtering.
pub fn extract_volume_and_chapter_numbers(title: &str) -> (Option<String>, Option<String>) {
    let info = parse_semantic_info(title);
    let vol = info.vol_num.map(format_clean_num);
    let ch = if info.vol_num.is_some() {
        info.ch_num.map(format_clean_num)
    } else {
        info.ch_num.or(info.first_plain_num).map(format_clean_num)
    };
    (vol, ch)
}

/// Extracts a concise chapter/volume display badge from a filename or title, supporting
/// Arabic ordinals, glued Arabic keywords, decimal chapters/volumes, and side-story markers.
pub fn extract_chapter_badge(title: &str, fallback_one_based: usize) -> String {
    let info = parse_semantic_info(title);
    let ss_suffix = if info.has_side_story { " SS" } else { "" };

    match (info.vol_num, info.ch_num, info.year_num, info.first_plain_num) {
        (Some(v), Some(c), _, _) => format!("V{} · {}{}", format_clean_num(v), format_clean_num(c), ss_suffix),
        (Some(v), None, _, _) => format!("Vol {}{}", format_clean_num(v), ss_suffix),
        (None, Some(c), _, _) => format!("#{}{}", format_clean_num(c), ss_suffix),
        (None, None, Some(y), None) => format!("Y{}{}", format_clean_num(y), ss_suffix),
        (None, None, _, Some(n)) => format!("#{}{}", format_clean_num(n), ss_suffix),
        (None, None, _, None) => {
            if info.has_prologue {
                "Prologue".into()
            } else if info.has_side_story {
                "Side Story".into()
            } else if info.has_epilogue {
                "Epilogue".into()
            } else {
                format!("#{}", fallback_one_based)
            }
        }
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
    fn test_yahari_japanese_and_volume_ranges_and_site_tags() {
        let mut l2 = vec![
            "13DL.APP-Yahari Seishun Comic v16-18",
            "13DL.APP-Yahari Seishun Comic v01-03",
            "13DL.APP-Yahari Seishun Comic v21-22",
            "13DL.APP-Yahari Seishun Comic v01",
            "13DL.APP-Yahari Seishun Comic v05-12",
            "13DL.APP-Yahari Seishun Comic v04",
            "13DL.APP-Yahari Seishun Comic v13-15",
            "13DL.APP-Yahari Seishun Comic v13",
            "13DL.APP-Yahari Seishun Comic v01-05",
            "13DL.APP-Yahari Seishun Comic v02-03",
        ];
        l2.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(
            l2,
            vec![
                "13DL.APP-Yahari Seishun Comic v01",
                "13DL.APP-Yahari Seishun Comic v01-03",
                "13DL.APP-Yahari Seishun Comic v01-05",
                "13DL.APP-Yahari Seishun Comic v02-03",
                "13DL.APP-Yahari Seishun Comic v04",
                "13DL.APP-Yahari Seishun Comic v05-12",
                "13DL.APP-Yahari Seishun Comic v13",
                "13DL.APP-Yahari Seishun Comic v13-15",
                "13DL.APP-Yahari Seishun Comic v16-18",
                "13DL.APP-Yahari Seishun Comic v21-22",
            ]
        );

        let mut jp = vec![
            "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第14巻w",
            "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第02巻(電)",
            "13DL.APP-Yahari Ore no Seishun Rabukome comic v03",
            "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第01巻",
        ];
        jp.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(
            jp,
            vec![
                "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第01巻",
                "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第02巻(電)",
                "13DL.APP-Yahari Ore no Seishun Rabukome comic v03",
                "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第14巻w",
            ]
        );
        assert_eq!(
            extract_chapter_badge(
                "13DL.APP-[渡航×伊緒直道] やはり俺の青春ラブコメはまちがっている。@comic 第02巻(電)",
                1
            ),
            "Vol 2"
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
    fn test_classroom_of_the_elite_year1_arabic_ordinals_and_decimals() {
        let mut y1 = vec![
            "__السنة 1 - المجلد 11.75_",
            "فصل النخبة---المجلد التاسع",
            "__السنة 1 - المجلد 10_",
            "المجلد السابع---القصص الجانبية",
            "__السنة 1 - المجلد 11.5_",
            "فصل النخبة---المجلد الرابع",
            "المجلد 3 سنة 1",
            "السنة 1 - المجلد 2",
            "__السنة 1 - المجلد 1",
            "فصل النخبة---المجلد الثامن",
            "فصل النخبة -- المجلد الخامس",
            "فصل النخبة --- المجلد السادس",
            "فصل النخبة---المجلد السابع",
            "فصل النخبة--- المجلد 4.5",
            "__السنة 1 - المجلد 11_",
        ];
        y1.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(
            y1,
            vec![
                "__السنة 1 - المجلد 1",
                "السنة 1 - المجلد 2",
                "المجلد 3 سنة 1",
                "فصل النخبة---المجلد الرابع",
                "فصل النخبة--- المجلد 4.5",
                "فصل النخبة -- المجلد الخامس",
                "فصل النخبة --- المجلد السادس",
                "فصل النخبة---المجلد السابع",
                "المجلد السابع---القصص الجانبية",
                "فصل النخبة---المجلد الثامن",
                "فصل النخبة---المجلد التاسع",
                "__السنة 1 - المجلد 10_",
                "__السنة 1 - المجلد 11_",
                "__السنة 1 - المجلد 11.5_",
                "__السنة 1 - المجلد 11.75_",
            ]
        );
    }

    #[test]
    fn test_classroom_of_the_elite_year2_and_year3_glued_arabic() {
        let mut y2 = vec![
            "__السنة 2 - المجلد 10.25_",
            "السنة 2 - المجلد 12.5",
            "__المجلد 0_",
            "__السنة 2 - المجلد 9.5_",
            "__السنة 2 - المجلد 09_",
            "__السنة 2 - المجلد 10_",
            "السنة 2 - المجلد 12",
            "__السنة 2 - المجلد 4.5_",
            "__السنة 2 - المجلد 01_",
        ];
        y2.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(
            y2,
            vec![
                "__المجلد 0_",
                "__السنة 2 - المجلد 01_",
                "__السنة 2 - المجلد 4.5_",
                "__السنة 2 - المجلد 09_",
                "__السنة 2 - المجلد 9.5_",
                "__السنة 2 - المجلد 10_",
                "__السنة 2 - المجلد 10.25_",
                "السنة 2 - المجلد 12",
                "السنة 2 - المجلد 12.5",
            ]
        );

        let mut y3 = vec![
            "السنة_الثالثة_المجلد_الثالث_NTSub",
            "السنة_الثالثة_المجلدالثاني_نسخة_معدلة",
            "السنة 3 - المجلد 1",
        ];
        y3.sort_by(|a, b| smart_chapter_cmp(a, b));
        assert_eq!(
            y3,
            vec![
                "السنة 3 - المجلد 1",
                "السنة_الثالثة_المجلدالثاني_نسخة_معدلة",
                "السنة_الثالثة_المجلد_الثالث_NTSub",
            ]
        );
    }

    #[test]
    fn test_extract_chapter_badge() {
        assert_eq!(extract_chapter_badge("الفصل 34", 1), "#34");
        assert_eq!(extract_chapter_badge("الفصل ١٢", 1), "#12");
        assert_eq!(extract_chapter_badge("Ch-10.5", 1), "#10.5");
        assert_eq!(extract_chapter_badge("Pandora Hearts - 005", 1), "#5");
        assert_eq!(extract_chapter_badge("Vol 2 Ch 10.5", 1), "V2 · 10.5");
        assert_eq!(extract_chapter_badge("المجلد 3", 1), "Vol 3");
        assert_eq!(extract_chapter_badge("فصل النخبة---المجلد الرابع", 1), "Vol 4");
        assert_eq!(extract_chapter_badge("المجلد السابع---القصص الجانبية", 1), "Vol 7 SS");
        assert_eq!(extract_chapter_badge("السنة_الثالثة_المجلدالثاني_نسخة_معدلة", 1), "Vol 2");
        assert_eq!(extract_chapter_badge("__السنة 2 - المجلد 10.25_", 1), "Vol 10.25");
        assert_eq!(extract_chapter_badge("__المجلد 0_", 1), "Vol 0");
        assert_eq!(extract_chapter_badge("السنة 1", 1), "Y1");
        assert_eq!(extract_chapter_badge("Prologue", 7), "Prologue");
    }
}
