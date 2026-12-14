use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuestionOption {
    pub label: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuestionItem {
    pub question: String,
    pub header: Option<String>,
    #[serde(default)]
    pub options: Vec<QuestionOption>,
    #[serde(default, alias = "multiSelect")]
    pub multi_select: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuestionPrompt {
    pub id: String,
    pub questions: Vec<QuestionItem>,
}

pub fn parse_tool_question(tool_id: &str, name: &str, input: &Value) -> Option<QuestionPrompt> {
    if !matches!(name, "AskUserQuestion" | "ask_question") {
        return None;
    }
    let questions: Vec<QuestionItem> = serde_json::from_value(input.get("questions")?.clone()).ok()?;
    if questions.is_empty() {
        return None;
    }
    Some(QuestionPrompt { id: tool_id.into(), questions })
}

pub fn parse_text_question(text: &str) -> Option<QuestionPrompt> {
    let (_, payload) = text.split_once("[OMNICHAT_QUESTION]")?;
    let (payload, _) = payload.split_once("[/OMNICHAT_QUESTION]")?;
    let prompt: QuestionPrompt = serde_json::from_str(payload).ok()?;
    (!prompt.questions.is_empty()).then_some(prompt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_supported_tool_questions() {
        let input = json!({
            "questions": [{
                "question": "Which targets?",
                "header": "Targets",
                "options": [{"label": "Linux", "description": "Server builds"}],
                "multiSelect": true
            }, {"question": "Any notes?", "multi_select": false}]
        });
        for name in ["AskUserQuestion", "ask_question"] {
            let prompt = parse_tool_question("tool-1", name, &input).unwrap();
            assert_eq!(prompt.id, "tool-1");
            assert_eq!(prompt.questions.len(), 2);
            let first = &prompt.questions[0];
            assert_eq!(first.header.as_deref(), Some("Targets"));
            assert_eq!(first.options[0].label, "Linux");
            assert_eq!(first.options[0].description.as_deref(), Some("Server builds"));
            assert!(first.multi_select);
            assert!(!prompt.questions[1].multi_select);
        }
        assert!(parse_tool_question("tool-1", "OtherTool", &input).is_none());
        assert!(parse_tool_question("tool-1", "ask_question", &json!({})).is_none());
    }

    #[test]
    fn parses_tagged_text_with_surrounding_prose() {
        let text = r#"Before [OMNICHAT_QUESTION]
        {"id":"text-1","questions":[{"question":"Continue?","options":[{"label":"Yes"}]}]}
        [/OMNICHAT_QUESTION] after"#;
        let prompt = parse_text_question(text).unwrap();
        assert_eq!(prompt.id, "text-1");
        let item = &prompt.questions[0];
        assert_eq!(item.question, "Continue?");
        assert_eq!(item.options[0].label, "Yes");
        assert!(!item.multi_select);
    }

    #[test]
    fn rejects_invalid_tagged_text() {
        assert!(parse_text_question("ordinary text").is_none());
        assert!(parse_text_question("[OMNICHAT_QUESTION]{}").is_none());
        assert!(parse_text_question("[OMNICHAT_QUESTION]{[/OMNICHAT_QUESTION]").is_none());
    }
}
