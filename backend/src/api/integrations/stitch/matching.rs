//! Khớp dự án Stitch với workspace theo tên. Chỉ nhận khi có đúng một kết quả, mơ hồ thì để người dùng chọn.
use super::project::normalize_id;
use serde_json::Value;

/// Bỏ hoa thường, dấu tiếng Việt và mọi ký tự không phải chữ số: "Dự án-Một" thành "duanmot".
pub fn fold(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(|c| match c {
        'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ' | 'ặ' | 'ẳ' | 'ẵ' => 'a',
        'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => 'e',
        'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
        'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ' | 'ợ' | 'ở' | 'ỡ' => 'o',
        'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => 'u',
        'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        'đ' => 'd',
        other => other,
    }).collect()
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '/' | ':' | '|')).map(fold).filter(|w| !w.is_empty()).collect()
}

/// ID của dự án Stitch duy nhất trùng tên workspace; không có thì xét tên bắt đầu bằng tên workspace
/// ("Cascade IDE-Dashboard v0.5" thuộc workspace "cascade").
pub fn unique_match(projects: &Value, names: &[&str]) -> Option<String> {
    let names: Vec<Vec<String>> = names.iter().map(|n| words(n)).filter(|w| !w.is_empty()).collect();
    let list = projects.as_array().or_else(|| projects["projects"].as_array())?;
    let pick = |test: &dyn Fn(&str) -> bool| -> Vec<&Value> {
        list.iter().filter(|p| p["title"].as_str().is_some_and(test)).collect()
    };
    let mut hits = pick(&|t| names.iter().any(|n| n.concat() == fold(t)));
    if hits.is_empty() { hits = pick(&|t| names.iter().any(|n| words(t).starts_with(n))); }
    let [only] = hits[..] else { return None };
    only["name"].as_str().or_else(|| only["id"].as_str()).map(normalize_id).filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{fold, unique_match};
    use serde_json::json;

    #[test]
    fn folds_case_accents_and_separators() {
        assert_eq!(fold("Dự án-Một"), "duanmot");
        assert_eq!(fold("Đường Về Nhà"), "duongvenha");
        assert_eq!(fold("du\u{0323}\u{031b} a\u{0301}n"), "duan");
    }

    #[test]
    fn accepts_exactly_one_match() {
        let list = json!({ "projects": [{ "name": "projects/11111111111", "title": "Cascade" }, { "name": "projects/22222222222", "title": "Cascade Landing" }] });
        assert_eq!(unique_match(&list, &["cascade", "Cascade"]).as_deref(), Some("11111111111"));
    }

    #[test]
    fn falls_back_to_unique_whole_word_prefix() {
        let list = json!({ "projects": [{ "name": "projects/1", "title": "Cascade IDE-Dashboard v0.5" }, { "name": "projects/2", "title": "Cascadex" }] });
        assert_eq!(unique_match(&list, &["cascade"]).as_deref(), Some("1"));
        let two = json!({ "projects": [{ "name": "projects/1", "title": "Cascade A" }, { "name": "projects/2", "title": "Cascade B" }] });
        assert_eq!(unique_match(&two, &["cascade"]), None);
    }

    #[test]
    fn refuses_when_ambiguous_or_missing() {
        let twice = json!({ "projects": [{ "name": "projects/1", "title": "Cascade" }, { "name": "projects/2", "title": "CASCADE" }] });
        assert_eq!(unique_match(&twice, &["cascade"]), None);
        assert_eq!(unique_match(&twice, &["homenas"]), None);
        assert_eq!(unique_match(&json!({ "projects": [{ "name": "projects/1", "title": "" }] }), &[""]), None);
        assert_eq!(unique_match(&json!({}), &["cascade"]), None);
    }
}
