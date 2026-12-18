//! Đọc trạng thái đăng nhập từ output thật của 3 CLI (đã bỏ email, tổ chức) và lời nhắc mã thiết bị của codex.

use cascade_server::cli_auth::parse::{self, AuthState};

#[test]
fn claude_status_json_keeps_only_flag_method_plan() {
    let on = parse::claude(r#"{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro","email":"a@b.c","orgName":"X"}"#);
    assert_eq!(on, AuthState { cli: "claude".into(), logged_in: Some(true), method: Some("subscription".into()), plan: Some("pro".into()), error: None });
    let off = parse::claude(r#"{"loggedIn":false,"authMethod":"none","apiProvider":"firstParty"}"#);
    assert_eq!((off.logged_in, off.method), (Some(false), None));
    assert_eq!(parse::claude(r#"{"loggedIn":true,"authMethod":"api_key"}"#).method.as_deref(), Some("api_key"));
    let junk = parse::claude("\u{1b}[31mError: boom\u{1b}[0m\n");
    assert_eq!((junk.logged_in, junk.error.as_deref()), (None, Some("Error: boom")));
}

#[test]
fn codex_and_agy_status() {
    assert_eq!(parse::codex("Not logged in\n").logged_in, Some(false));
    let chat = parse::codex("Logged in using ChatGPT\n");
    assert_eq!((chat.logged_in, chat.method.as_deref()), (Some(true), Some("subscription")));
    assert_eq!(parse::codex("Logged in using an API key - sk-***abc\n").method.as_deref(), Some("api_key"));
    assert_eq!(parse::codex("Error loading configuration: CODEX_HOME points to x").logged_in, None);
    assert_eq!(parse::agy(Some(0), "").logged_in, Some(true));
    assert_eq!(parse::agy(Some(1), "Error: not signed in; run 'agy login' to sign in").logged_in, Some(false));
    assert_eq!(parse::agy(None, "killed").logged_in, None);
    assert_eq!(parse::agy(Some(1), "HTTP 429 rate_limit exceeded").logged_in, None);
}

#[test]
fn device_prompt_from_real_codex_output() {
    let out = "\nWelcome to Codex [v\u{1b}[90m0.179.0\u{1b}[0m]\n\n1. Open this link in your browser and sign in to your account\n   \u{1b}[94mhttps://auth.openai.com/codex/device\u{1b}[0m\n\n2. Enter this one-time code \u{1b}[90m(expires in 15 minutes)\u{1b}[0m\n   \u{1b}[94mAB12-CD345\u{1b}[0m\n";
    let (url, code) = parse::device_prompt(out);
    assert_eq!(url.as_deref(), Some("https://auth.openai.com/codex/device"));
    assert_eq!(code.as_deref(), Some("AB12-CD345"));
    assert_eq!(parse::device_prompt("1. Open this link"), (None, None));
    assert_eq!(parse::device_prompt("a-b TEXT-ok x"), (None, None));
    assert_eq!(parse::strip_ansi("\u{1b}[1;94mxin chào\u{1b}[0m"), "xin chào");
}
