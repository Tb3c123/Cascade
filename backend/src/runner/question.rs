//! Một điểm chuẩn hoá câu hỏi cho cả 3 CLI: MCP, tool gốc và thẻ text.

use serde::Serialize;
use serde_json::Value;
use std::ops::Range;

#[derive(Clone, Debug, Serialize)]
pub struct QuestionOption {
    pub label: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct QuestionItem {
    pub question: String,
    pub header: Option<String>,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct QuestionPrompt {
    pub id: String,
    pub questions: Vec<QuestionItem>,
}

pub const SHAPE_HINT: &str = r#"{"questions":[{"question":"...","options":[{"label":"...","description":"..."}],"multiSelect":false}]}"#;

pub const Q_START: &str = "[CASCADE_QUESTION]";
const Q_END: &str = "[/CASCADE_QUESTION]";

fn text_of(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
}

/// Option nhận chuỗi hoặc object. Bỏ chuỗi rỗng và trùng nhãn; object thiếu nhãn là payload sai.
fn options_of(raw: Option<&Value>) -> Option<Vec<QuestionOption>> {
    let list = match raw {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(v) => v.as_array()?,
    };
    let mut out: Vec<QuestionOption> = Vec::new();
    for item in list {
        let (label, description) = match item {
            Value::String(s) => (s.trim().to_string(), None),
            _ => (text_of(item, &["label", "value", "text"])?, text_of(item, &["description"])),
        };
        if !label.is_empty() && !out.iter().any(|o| o.label == label) {
            out.push(QuestionOption { label, description });
        }
    }
    (list.is_empty() || !out.is_empty()).then_some(out)
}

/// `None` nếu không dựng được thẻ đọc được.
pub fn normalize(fallback_id: &str, raw: &Value) -> Option<QuestionPrompt> {
    let questions = raw.get("questions")?.as_array()?.iter().map(|q| {
        Some(QuestionItem {
            question: text_of(q, &["question"])?,
            header: text_of(q, &["header"]),
            options: options_of(q.get("options"))?,
            multi_select: ["multi_select", "multiSelect", "is_multi_select"].iter()
                .any(|k| q.get(k).and_then(Value::as_bool) == Some(true)),
        })
    }).collect::<Option<Vec<_>>>()?;
    let id = text_of(raw, &["id"]).unwrap_or_else(|| fallback_id.to_string());
    (!questions.is_empty()).then_some(QuestionPrompt { id, questions })
}

pub fn parse_tool_question(tool_id: &str, name: &str, input: &Value) -> Option<QuestionPrompt> {
    matches!(name, "AskUserQuestion" | "ask_question").then(|| normalize(tool_id, input)).flatten()
}

/// Thẻ text hợp lệ đầu tiên và khoảng byte của phần JSON bên trong.
pub fn find_in_text(text: &str) -> Option<(Range<usize>, QuestionPrompt)> {
    text.match_indices(Q_START).find_map(|(at, _)| {
        let start = at + Q_START.len();
        let end = start + text[start..].find(Q_END)?;
        let raw: Value = serde_json::from_str(text[start..end].trim()).ok()?;
        Some((start..end, normalize("q-text", &raw)?))
    })
}

/// Viết lại JSON trong thẻ về dạng chuẩn; giữ nguyên mọi văn bản xung quanh.
pub fn normalize_content(text: &str) -> String {
    let mut out = text.to_string();
    if let Some((range, prompt)) = find_in_text(text) {
        if let Ok(json) = serde_json::to_string(&prompt) {
            out.replace_range(range, &json);
        }
    }
    out
}

/// Gắn thẻ vào nội dung tin nhắn nếu chưa có thẻ hợp lệ nào.
pub fn append_tag(text: &mut String, prompt: &impl Serialize) {
    if find_in_text(text).is_none() {
        if let Ok(json) = serde_json::to_string(prompt) {
            text.push_str(&format!("\n{Q_START}{json}{Q_END}"));
        }
    }
}

#[cfg(test)]
#[path = "question_tests.rs"]
mod tests;
