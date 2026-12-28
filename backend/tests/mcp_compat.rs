//! Quét token trần và huy hiệu tương thích tĩnh.

#[allow(dead_code)]
mod common;

use cascade_server::config::AppConfig;
use cascade_server::mcp::{custom, routes, token_scan};
use serde_json::{json, Value};

const KEY: &str = "abcdefghij0123456789";

fn kinds(args: &[&str], url: &str) -> Vec<&'static str> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    token_scan::scan(&args, url).iter().map(|w| w.kind).collect()
}

#[test]
fn no_false_positive() {
    for a in ["task-master-ai", "--token=${VAR}", "disk-usage-report-for-server", "my-sk-abcdefghij0123456789", "Bearer ${VAR}",
        "sk-<your-key-goes-here>", "sk-YOUR_KEY_abcdefghij012345", "sk-short"] {
        assert!(kinds(&[a], "").is_empty(), "{a}");
    }
    for v in ["${TOKEN_VARIABLE_NAME}", "<paste-your-token-here>", "YOUR_API_KEY_GOES_HERE", "short"] {
        assert!(kinds(&["--api-key", v], "").is_empty(), "{v}");
    }
    for u in ["https://x.dev/mcp", "https://x.dev?api_key=${KEY}", "https://x.dev?token=<token>", "https://x.dev?key=YOUR_KEY",
        "https://u:${PASS}@x.dev", "https://x.dev?monkey=banana"] {
        assert!(kinds(&[], u).is_empty(), "{u}");
    }
}

#[test]
fn finds_plain_tokens() {
    assert_eq!(kinds(&[&format!("sk-{KEY}")], ""), ["token_prefix"]);
    assert_eq!(kinds(&[&format!("--auth=ghp_{KEY}")], ""), ["token_prefix"]);
    assert_eq!(kinds(&[&format!("Authorization: Bearer {KEY}")], ""), ["token_prefix"]);
    for flag in ["--api-key", "--token", "--secret"] {
        assert_eq!(kinds(&[flag, KEY], ""), ["flag_value"], "{flag}");
    }
    assert_eq!(kinds(&[], "https://u:p@host/mcp"), ["url_userinfo"]);
    assert_eq!(kinds(&[], &format!("https://host/mcp?a=1&api_key={KEY}")), ["url_query"]);
    let found = token_scan::scan(&["-y".into(), format!("sk-{KEY}")], "");
    assert_eq!(found[0].location, "args[1]");
    assert!(!json!(found).to_string().contains(KEY));
}

fn save(c: &AppConfig, id: &str, extra: Value) {
    let mut v = json!({"id": id, "kind": "stdio", "command": "node", "clis": ["codex"]});
    v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    custom::upsert(c, serde_json::from_value(v).unwrap()).unwrap();
}

fn codes(c: &AppConfig, id: &str) -> Vec<String> {
    let v = routes::view(c);
    let item = v["custom"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap();
    let w = item["compat"]["warnings"].as_array().unwrap();
    assert_eq!(item["compat"]["ok"], w.is_empty());
    w.iter().map(|x| format!("{}:{}", x["cli"].as_str().unwrap(), x["code"].as_str().unwrap())).collect()
}

#[test]
fn view_reports_compat() {
    let app = common::new_test_app();
    let c = &app.config;
    save(c, "plain", json!({"args": ["--token", KEY]}));
    assert_eq!(codes(c, "plain"), ["all:plain_token"]);
    save(c, "one", json!({"secret_env": "SAME_KEY", "enabled": true}));
    assert!(codes(c, "one").is_empty());
    save(c, "two", json!({"secret_env": "SAME_KEY"}));
    assert_eq!(codes(c, "two"), ["codex:codex_secret_env"]);
    assert!(routes::view(c).to_string().contains("nếu bật sẽ trùng"));
    save(c, "enc", json!({"env": {"A": "value-aaaa"}}));
    let mut other = c.clone();
    other.master_key = [9u8; 32];
    assert_eq!(codes(&other, "enc"), ["all:env_decrypt"]);
    assert!(routes::view(c)["items"][0]["compat"]["ok"].as_bool().unwrap());
}
