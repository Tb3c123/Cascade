//! Nhập JSON `mcpServers` hai bước: `preview` chỉ đọc, `apply` đọc lại JSON gốc và chỉ tạo mới.

use super::custom::{upsert_in, CustomIn};
use super::import_parse::{parse, Candidate};
use super::{load_strict, modify, presets, token_scan, Update};
use crate::config::AppConfig;
use crate::error::AppError;
use serde::Deserialize;
use serde_json::{json, Map, Value};

const MAX_BYTES: usize = 256 * 1024;
const MAX_SERVERS: usize = 50;
const RESERVED: [&str; 4] = ["custom", "stitch", "cascade_context", "mcp-stitch"];

#[derive(Deserialize)]
pub struct PreviewIn { pub json: String }
#[derive(Deserialize)]
pub struct Item { pub key: String, pub id: String }
#[derive(Deserialize)]
pub struct ApplyIn { pub json: String, pub items: Vec<Item> }

fn bad(msg: impl Into<String>) -> AppError { AppError::BadRequest(msg.into()) }

fn servers(raw: &str) -> Result<Map<String, Value>, AppError> {
    if raw.len() > MAX_BYTES { return Err(bad("JSON lớn hơn 256 KB.")); }
    let mut v: Value = serde_json::from_str(raw).map_err(|e| bad(format!("JSON không hợp lệ ở dòng {}, cột {}.", e.line(), e.column())))?;
    let root = ["mcpServers", "servers"].into_iter().find(|k| v[*k].is_object()).ok_or_else(|| bad("Không thấy mục mcpServers hoặc servers."))?;
    let Value::Object(map) = v[root].take() else { return Err(bad("Không thấy mục mcpServers hoặc servers.")) };
    if map.len() > MAX_SERVERS { return Err(bad("Tối đa 50 server mỗi lần nhập.")); }
    Ok(map)
}

/// Mã hợp lệ suy từ tên trong JSON.
fn slug(key: &str) -> String {
    let mut out = String::new();
    for c in key.trim().chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_alphanumeric() || c == '_' { out.push(c); } else if !out.ends_with('-') { out.push('-'); }
        if out.len() == 32 { break; }
    }
    out.trim_matches(['-', '_']).to_string()
}

fn free_id(base: &str, taken: &[String]) -> String {
    let base = if base.len() < 2 { "mcp" } else { base };
    let blocked = |id: &str| presets::find(id).is_some() || RESERVED.contains(&id) || taken.iter().any(|t| t == id);
    if !blocked(base) { return base.into(); }
    (2..).map(|n| format!("{}-{n}", &base[..base.len().min(28)])).find(|id| !blocked(id)).unwrap_or_default()
}

pub fn preview(cfg: &AppConfig, raw: &str) -> Result<Value, AppError> {
    let map = servers(raw)?;
    let custom: Vec<String> = load_strict(cfg)?.custom.iter().map(|c| c.id().to_string()).collect();
    let ids: Vec<String> = map.keys().map(|k| slug(k)).collect();
    let mut taken = [custom.clone(), ids.clone()].concat();
    let (mut ready, mut skipped) = (Vec::new(), Vec::new());
    for ((key, v), id) in map.iter().zip(&ids) {
        let parsed = parse(key, v);
        let reason = match &parsed {
            Err(e) => Some((e.clone(), false)),
            Ok(_) if id.len() < 2 => Some(("Không tạo được mã hợp lệ từ tên này.".into(), true)),
            Ok(_) if presets::find(id).is_some() => Some(("Đã có trong Danh mục gợi ý".into(), true)),
            Ok(_) if RESERVED.contains(&id.as_str()) => Some(("Mã trùng MCP có sẵn".into(), true)),
            Ok(_) if custom.contains(id) => Some(("Đã tồn tại MCP cùng mã".into(), true)),
            Ok(_) if ids.iter().filter(|x| *x == id).count() > 1 => Some((format!("Nhiều tên cùng ra mã {id}"), true)),
            Ok(_) => None,
        };
        match (reason, parsed) {
            (None, Ok(Candidate { def, secret, ignored })) => ready.push(json!({
                "key": key, "id": id, "label": def.name, "transport": def.kind, "env_keys": def.env.keys().collect::<Vec<_>>(),
                "has_header": secret.is_some(), "ignored_fields": ignored, "token_warnings": token_scan::scan(&def.args, &def.url),
            })),
            (Some((reason, can_rename)), _) => {
                let suggested = if can_rename { free_id(id, &taken) } else { id.clone() };
                taken.push(suggested.clone());
                skipped.push(json!({ "key": key, "suggested_id": suggested, "reason": reason, "can_rename": can_rename }));
            }
            (None, Err(_)) => {}
        }
    }
    Ok(json!({ "ready": ready, "skipped": skipped }))
}

/// Ghi cả lô trong một lần giữ khóa; một mục lỗi thì không ghi gì. Mọi mục mới đều tắt nên không cần đồng bộ agy.
pub fn apply(cfg: &AppConfig, inp: ApplyIn) -> Result<Vec<String>, AppError> {
    let map = servers(&inp.json)?;
    if inp.items.is_empty() || inp.items.len() > MAX_SERVERS { return Err(bad("Chọn từ 1 đến 50 MCP để nhập.")); }
    modify(cfg, |s| {
        let mut imported = Vec::new();
        for Item { key, id } in &inp.items {
            let fail = |e: String| bad(format!("{key}: {e}"));
            let v = map.get(key).ok_or_else(|| fail("không có trong JSON.".into()))?;
            let Candidate { mut def, secret, .. } = parse(key, v).map_err(fail)?;
            def.id = id.trim().to_string();
            let update = Update { enabled: Some(false), secret, ..Default::default() };
            upsert_in(cfg, s, CustomIn { def, create: true, update }).map_err(|e| fail(e.to_string()))?;
            imported.push(id.trim().to_string());
        }
        Ok(imported)
    })
}
