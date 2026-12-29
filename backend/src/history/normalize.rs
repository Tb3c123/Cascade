//! Chuẩn hóa chữ cho chỉ mục và câu tìm. Lúc ghi và lúc tìm phải đi qua cùng một hàm.
use crate::session::visible::visible;
use std::collections::HashSet;

/// `đ` không phải chữ có dấu theo Unicode nên `remove_diacritics` của FTS5 không đổi nó thành `d`.
const BASES: [(char, &str); 7] = [
    ('a', "àáảãạăằắẳẵặâầấẩẫậ"), ('e', "èéẻẽẹêềếểễệ"), ('i', "ìíỉĩị"), ('o', "òóỏõọôồốổỗộơờớởỡợ"),
    ('u', "ùúủũụưừứửữự"), ('y', "ỳýỷỹỵ"), ('d', "đ"),
];
const MAX_REFS: usize = 8_000;
const MAX_TERMS: usize = 16;

/// Một ký tự ra đúng một ký tự, để vị trí trong bản chuẩn hóa khớp bản gốc.
pub fn fold_char(c: char) -> char {
    if c.is_ascii() { return c.to_ascii_lowercase(); }
    let low = c.to_lowercase().next().unwrap_or(c);
    BASES.iter().find(|(_, set)| set.contains(low)).map_or(low, |(base, _)| *base)
}

pub fn fold(text: &str) -> String { text.chars().map(fold_char).collect() }

/// Phần chữ của tin: bỏ suy nghĩ, thẻ worker và mọi khối `[CASCADE_*]…[/CASCADE_*]`.
pub fn clean(content: &str) -> String {
    let mut text = visible(content);
    let mut from = 0;
    while let Some(at) = text[from..].find("[CASCADE_").map(|i| i + from) {
        let Some(close) = text[at..].find(']') else { break };
        let end_tag = format!("[/{}", &text[at + 1..=at + close]);
        match text[at..].find(&end_tag) {
            Some(len) => text.replace_range(at..at + len + end_tag.len(), ""),
            None => from = at + 1,
        }
    }
    text.trim().to_string()
}

/// `buildTurnPrompt`, `run_repo`, `HTMLParser` → các từ con.
fn sub_words(piece: &str) -> Vec<String> {
    let chars: Vec<char> = piece.chars().collect();
    let mut out = vec![String::new()];
    for (i, &c) in chars.iter().enumerate() {
        let after_lower = i > 0 && c.is_ascii_uppercase() && !chars[i - 1].is_ascii_uppercase();
        let acronym_end = i > 0 && c.is_ascii_uppercase() && chars[i - 1].is_ascii_uppercase()
            && chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
        if c == '_' || after_lower || acronym_end { out.push(String::new()); }
        if let Some(word) = out.last_mut().filter(|_| c != '_') { word.push(c); }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Tên tệp, đường dẫn và định danh trong tin; định danh ghép được thêm dạng tách từ và dạng viết liền.
pub fn refs(text: &str) -> String {
    let (mut seen, mut out) = (HashSet::new(), String::new());
    for raw in text.split(|c: char| !(c.is_ascii_alphanumeric() || "_-./".contains(c))) {
        let word = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let named = word.contains(['_', '/', '.']) || sub_words(word).len() > 1;
        if !(3..=200).contains(&word.len()) || !named || !seen.insert(word) { continue; }
        out.push_str(word);
        out.push(' ');
        for piece in word.split(['/', '.', '-']) {
            let subs = sub_words(piece);
            if subs.len() > 1 { out.push_str(&format!("{} {} ", subs.join(" "), subs.concat())); }
        }
        if out.len() > MAX_REFS { break; }
    }
    out.trim_end().to_string()
}

/// Các từ của câu tìm, đã bỏ dấu và bỏ ký tự có nghĩa với FTS5.
pub fn terms(query: &str) -> Vec<String> {
    let folded: String = query.chars().take(400).filter(|c| *c != '"').map(|c| if c.is_control() { ' ' } else { fold_char(c) }).collect();
    let mut seen = HashSet::new();
    folded.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric) && seen.insert(w.to_string()))
        .take(MAX_TERMS).map(str::to_string).collect()
}

/// Tách nhỏ các từ dính dấu câu (`a/b.rs`, `f(x`) cho lần tìm rộng nhất; dấu thanh rời vẫn thuộc về từ.
pub fn pieces(terms: &[String]) -> Vec<String> {
    let part_of_word = |c: char| c.is_alphanumeric() || ('\u{300}'..='\u{36f}').contains(&c);
    let mut seen = HashSet::new();
    terms.iter().flat_map(|t| t.split(move |c| !part_of_word(c))).filter(|w| !w.is_empty() && seen.insert(w.to_string()))
        .map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_strips_tags_and_splits_identifiers() {
        assert_eq!(fold("Đường ĐẾN Huế"), "duong den hue");
        let raw = "[CASCADE_THINKING]kín[/CASCADE_THINKING]Xong.\n[CASCADE_NO_REPORT]{\"commits\":1}[/CASCADE_NO_REPORT] [CASCADE_LẺ] hết";
        assert_eq!(clean(raw), "Xong.\n [CASCADE_LẺ] hết");
        let got = refs("Sửa src/db/run_repo.rs và buildTurnPrompt, HTMLParser; xong rồi.");
        for part in ["src/db/run_repo.rs", "run repo runrepo", "build Turn Prompt buildTurnPrompt", "HTML Parser"] {
            assert!(got.contains(part), "{part}: {got}");
        }
        assert!(!got.contains("xong"), "{got}");
        let words = terms("\"đường\" OR (x* -> đường a/b");
        assert_eq!(words, ["duong", "or", "(x*", "a/b"]);
        assert_eq!(pieces(&words), ["duong", "or", "x", "a", "b"]);
    }
}
