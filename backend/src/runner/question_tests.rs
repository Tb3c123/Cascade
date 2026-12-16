use super::*;
use serde_json::json;

#[test]
fn string_options_become_labelled_options() {
    let raw = json!({"questions": [{"question": "Bắt đầu?", "options": ["A", " B ", "A", ""], "is_multi_select": true}]});
    let prompt = normalize("q", &raw).unwrap();
    let item = &prompt.questions[0];
    assert_eq!(item.options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    assert!(item.multi_select);
}

#[test]
fn tool_questions_accept_object_options() {
    let input = json!({"questions": [{"question": "Which?", "header": "T", "multiSelect": true,
        "options": [{"label": "Linux", "description": "Server"}]}, {"question": "Notes?"}]});
    for name in ["AskUserQuestion", "ask_question"] {
        let p = parse_tool_question("tool-1", name, &input).unwrap();
        assert_eq!((p.id.as_str(), p.questions.len()), ("tool-1", 2));
        assert_eq!(p.questions[0].options[0].description.as_deref(), Some("Server"));
        assert!(p.questions[0].multi_select && p.questions[1].options.is_empty());
    }
    assert!(parse_tool_question("t", "OtherTool", &input).is_none());
}

#[test]
fn rejects_payloads_that_would_render_blank() {
    for raw in [json!({}), json!({"questions": []}), json!({"questions": ["Q?"]}),
        json!({"questions": [{"question": " "}]}), json!({"questions": [{"question": "Q", "options": [{}]}]}),
        json!({"questions": [{"question": "Q", "options": [""]}]}), json!({"questions": [{"question": "Q", "options": "A"}]})] {
        assert!(normalize("q", &raw).is_none(), "{raw}");
    }
}

#[test]
fn normalizes_tag_and_keeps_surrounding_text() {
    let text = "Trước [CASCADE_QUESTION]{...}[/CASCADE_QUESTION] giữa [CASCADE_QUESTION]{\"questions\":[{\"question\":\"Q?\",\"options\":[\"Có\"]}]}[/CASCADE_QUESTION] sau";
    let out = normalize_content(text);
    assert!(out.starts_with("Trước [CASCADE_QUESTION]{...}") && out.ends_with("[/CASCADE_QUESTION] sau"));
    assert!(out.contains(r#"{"label":"Có","description":null}"#));
    assert_eq!(find_in_text(&out).unwrap().1.id, "q-text");
    assert_eq!(normalize_content("không có thẻ"), "không có thẻ");
}

#[test]
fn appends_tag_only_once() {
    let prompt = normalize("q", &json!({"questions": [{"question": "Q?"}]})).unwrap();
    let mut text = String::from("Xin chọn");
    append_tag(&mut text, &prompt);
    append_tag(&mut text, &prompt);
    assert_eq!(text.matches("[CASCADE_QUESTION]").count(), 1);
}
