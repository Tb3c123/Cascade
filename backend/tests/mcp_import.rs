//! Nhập JSON `mcpServers`: phân loại ở bước xem trước, ghi nguyên lô ở bước áp dụng.

#[allow(dead_code)]
mod common;

use cascade_server::error::AppError;
use cascade_server::mcp::{self, custom, env_enc, import};
use serde_json::{json, Value};

fn find<'a>(list: &'a Value, key: &str) -> &'a Value { list.as_array().unwrap().iter().find(|x| x["key"] == key).unwrap() }

fn apply(c: &cascade_server::config::AppConfig, json: &str, items: Value) -> Result<Vec<String>, AppError> {
    import::apply(c, serde_json::from_value(json!({ "json": json, "items": items })).unwrap())
}

#[test]
fn preview_classifies_without_leaking() {
    let app = common::new_test_app();
    let c = &app.config;
    custom::upsert(c, serde_json::from_value(json!({"id": "mine", "kind": "stdio", "command": "node"})).unwrap()).unwrap();
    let raw = json!({"servers": {
        "Task Master": {"command": "npx", "args": ["-y", "task-master-ai"], "env": {"N": 5, "B": true, "S": "envsecret123"}, "disabled": false, "timeout": 9},
        "remote": {"type": "streamable-http", "url": "https://r.dev/mcp", "headers": {"authorization": "Bearer headersecret1"}},
        "context7": {"command": "npx"}, "mine": {"command": "node"}, "a b": {"command": "x"}, "a-b": {"command": "x"},
        "old": {"type": "sse", "url": "https://x.dev"}, "two": {"url": "https://x.dev", "headers": {"A": "12345678", "B": "12345678"}},
        "var": {"command": "x", "env": {"K": "${env:MY_VAR}"}}, "input": {"command": "x", "args": ["${input:pick}"]},
        "dir": {"command": "x", "cwd": "/p"}, "file": {"command": "x", "envFile": ".env"}, "both": {"command": "x", "url": "https://x.dev"},
        "mask": {"command": "x", "env": {"K": "•••"}}, "short": {"url": "https://x.dev", "headers": {"A": "Basic abc"}},
    }}).to_string();
    let out = import::preview(c, &raw).unwrap();
    assert!(!out.to_string().contains("envsecret123") && !out.to_string().contains("headersecret1"));
    assert_eq!(out["ready"].as_array().unwrap().len(), 2);
    let t = find(&out["ready"], "Task Master");
    assert_eq!((t["id"].clone(), t["env_keys"].clone(), t["ignored_fields"].clone()), (json!("task-master"), json!(["B", "N", "S"]), json!(["disabled", "timeout"])));
    let r = find(&out["ready"], "remote");
    assert_eq!((r["transport"].clone(), r["has_header"].clone()), (json!("http"), json!(true)));
    for key in ["context7", "mine", "a b", "a-b"] { assert_eq!(find(&out["skipped"], key)["can_rename"], true, "{key}"); }
    assert_eq!(find(&out["skipped"], "context7")["reason"], "Đã có trong Danh mục gợi ý");
    assert_eq!(find(&out["skipped"], "context7")["suggested_id"], "context7-2");
    assert_eq!(find(&out["skipped"], "mine")["reason"], "Đã tồn tại MCP cùng mã");
    for (key, part) in [("old", "sse"), ("two", "1 header"), ("var", "MY_VAR"), ("input", "pick"), ("dir", "cwd"),
        ("file", "envFile"), ("both", "command và url"), ("mask", "K"), ("short", "8–500")] {
        let x = find(&out["skipped"], key);
        assert!(x["can_rename"] == false && x["reason"].as_str().unwrap().contains(part), "{key}: {x}");
    }
}

#[test]
fn limits_and_parse_errors() {
    let app = common::new_test_app();
    let msg = |raw: &str| match import::preview(&app.config, raw) { Err(AppError::BadRequest(m)) => m, x => panic!("{x:?}") };
    assert!(msg(&" ".repeat(256 * 1024 + 1)).contains("256 KB"));
    let many: serde_json::Map<String, Value> = (0..51).map(|i| (format!("s{i}"), json!({"command": "x"}))).collect();
    assert!(msg(&json!({ "mcpServers": many }).to_string()).contains("50"));
    let broken = msg("{\n \"mcpServers\": {\"a\": \"topsecret\" oops");
    assert!(broken.contains("dòng 2") && !broken.contains("topsecret"), "{broken}");
    assert!(msg("{}").contains("mcpServers"));
}

#[test]
fn apply_is_all_or_nothing_and_disabled() {
    let app = common::new_test_app();
    let c = &app.config;
    let raw = json!({"mcpServers": {
        "good": {"command": "node", "env": {"A": "value-aaaa", "E": ""}}, "context7": {"command": "npx"},
        "web": {"url": "https://w.dev", "headers": {"X-Key": "headersecret1"}}, "old": {"type": "sse", "url": "https://x.dev"},
    }}).to_string();
    let one = |k: &str, id: &str| json!({ "key": k, "id": id });
    for bad in [one("context7", "context7"), one("old", "old"), one("missing", "nope"), one("web", "good")] {
        assert!(matches!(apply(c, &raw, json!([one("good", "good"), bad])), Err(AppError::BadRequest(_))), "{bad}");
        assert!(!c.data_dir.join("mcp.json").exists());
    }
    let done = apply(c, &raw, json!([one("good", "good"), one("context7", "context7-2"), one("web", "web")])).unwrap();
    assert_eq!(done, ["good", "context7-2", "web"]);
    let s = mcp::load(c);
    assert!(s.custom.iter().all(|x| !x.entry.enabled) && s.agy_synced.is_empty());
    assert!(s.custom[0].def.env["A"].starts_with(env_enc::PREFIX));
    assert_eq!(s.custom[0].def.env["E"], "");
    assert_eq!(mcp::secret_of(c, &s.custom[2].entry).as_deref(), Some("headersecret1"));
    assert_eq!((s.custom[2].def.secret_header.as_deref(), s.custom[2].def.secret_prefix.as_deref()), (Some("X-Key"), Some("")));
    assert!(apply(c, &raw, json!([one("good", "good")])).is_err(), "chỉ tạo mới");
}
