//! Danh mục trả cho giao diện. Không bao giờ có khóa hay giá trị env: chỉ `has_secret`, `hint` và tên biến env.

use super::custom::{Custom, KEEP};
use super::{available, compat, entry_of, env_enc, load, presets::PRESETS, probe_cache, resolve, Active, Stored};
use crate::config::AppConfig;
use serde_json::{json, Value};

fn badges(cfg: &AppConfig, s: &Stored, id: &str, active: Option<Active>, mut item: Value) -> Value {
    item["compat"] = compat::of(cfg, s, id);
    item["last_probe"] = json!(active.and_then(|a| probe_cache::get(&a)));
    item
}

fn custom_item(cfg: &AppConfig, s: &Stored, c: &Custom) -> Value {
    let (d, e) = (&c.def, &c.entry);
    let env: serde_json::Map<String, Value> = d.env.keys().map(|k| (k.clone(), KEEP.into())).collect();
    let item = json!({
        "id": d.id, "name": d.name, "kind": d.kind, "url": d.url, "command": d.command, "args": d.args, "env": env,
        "has_env": !d.env.is_empty(), "env_encrypted": d.env.values().any(|v| v.starts_with(env_enc::PREFIX)),
        "env_error": env_enc::open_all(cfg, &d.env).is_none(),
        "secret_header": d.secret_header, "secret_prefix": d.secret_prefix, "secret_env": d.secret_env,
        "takes_secret": c.key().is_some(), "has_secret": e.secret.is_some(), "hint": e.hint,
        "enabled": e.enabled, "clis": e.clis,
    });
    badges(cfg, s, &d.id, c.resolve(cfg).ok(), item)
}

pub fn view(cfg: &AppConfig) -> Value {
    let s = load(cfg);
    let items: Vec<Value> = PRESETS.iter().map(|p| {
        let e = entry_of(&s, p.id);
        let run = if p.is_http() { p.url.to_string() } else { format!("{} {}", p.command, p.args.join(" ")) };
        let item = json!({
            "id": p.id, "name": p.name, "purpose": p.purpose, "kind": if p.is_http() { "http" } else { "stdio" },
            "run": super::fill(cfg, &run), "needs": p.needs, "license": p.license,
            "secret_label": (p.secret.is_some()).then_some(p.secret_label), "secret_required": p.secret_required,
            "available": available(cfg, p), "enabled": e.enabled, "clis": e.clis, "hint": e.hint,
        });
        badges(cfg, &s, p.id, Some(resolve(cfg, p, &e)), item)
    }).collect();
    let stitch = !crate::api::integrations::stitch::load_stitch_key(cfg).is_empty();
    json!({
        "items": items,
        "plugin_mcp": crate::plugins::mcp::rows(cfg),
        "custom": s.custom.iter().map(|c| custom_item(cfg, &s, c)).collect::<Vec<_>>(),
        "builtin": [
            { "id": "cascade_context", "name": "Cascade context", "purpose": "Hỏi người dùng, giao việc cho CLI khác, ngữ cảnh workspace", "enabled": true },
            { "id": "stitch", "name": "Stitch", "purpose": "Sinh và sửa màn hình thiết kế (khóa mã hóa, đặt ở tab Kết nối)", "enabled": stitch,
              "hint": super::stitch_key::hint(cfg) },
        ],
    })
}
